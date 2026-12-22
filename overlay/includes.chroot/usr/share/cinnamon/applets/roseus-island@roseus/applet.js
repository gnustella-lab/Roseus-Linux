// Roseus Dynamic Island — ilha dinâmica de notificações.
//
// O applet é a pill do sino no painel superior. A "ilha" é um ator de
// sobreposição (chrome) que nasce exatamente sobre a pill e cresce com tween
// mostrando a notificação atual. Reutiliza a API real de notificações do
// Cinnamon (messageTray): mesmo histórico, mesmas ações e mesmos atalhos do
// applet nativo, sem duplicar o sino.
//
// Com suppressPopups ligado o applet não escreve nenhuma chave global: ele
// redireciona, de forma reversível, só a instância de
// Main.messageTray._showNotification. Quando o Cinnamon realmente entregaria
// um banner, a fila do tray é consumida e a notificação vai para a ilha; nos
// demais casos o método nativo original é chamado.

const Applet = imports.ui.applet;
const AppletManager = imports.ui.appletManager;
const Main = imports.ui.main;
const St = imports.gi.St;
const Clutter = imports.gi.Clutter;
const Gio = imports.gi.Gio;
const GLib = imports.gi.GLib;
const Pango = imports.gi.Pango;
const Atk = imports.gi.Atk;
const Mainloop = imports.mainloop;
const Tweener = imports.ui.tweener;
const PopupMenu = imports.ui.popupMenu;
const Settings = imports.ui.settings;
const MessageTray = imports.ui.messageTray;
const Urgency = MessageTray.Urgency;
const NotificationDestroyedReason = MessageTray.NotificationDestroyedReason;
const Util = imports.misc.util;
const CinnamonDesktop = imports.gi.CinnamonDesktop;
const Gettext = imports.gettext.domain("cinnamon-applets");

const _ = (s) => Gettext.gettext(s);
const ngettext = (s, p, n) => Gettext.ngettext(s, p, n);

const MAX_WIDTH = 430;          // largura máxima da ilha expandida
const SCREEN_MARGIN = 32;       // folga em relação às bordas do monitor
const SIDE_PADDING = 14;        // recuo lateral do ator da notificação
const RADIUS_COLLAPSED = 10;    // raio inferior da pill
const RADIUS_EXPANDED = 22;     // raio inferior da ilha aberta
const MEDIA_CHARS = 28;         // título da mídia na pill, em caracteres
const MPRIS_PREFIX = 'org.mpris.MediaPlayer2.';
const MPRIS_PATH = '/org/mpris/MediaPlayer2';
const MPRIS_PLAYER = 'org.mpris.MediaPlayer2.Player';
const PK_NAME = 'org.freedesktop.PackageKit';
const PK_TRANSACTION = 'org.freedesktop.PackageKit.Transaction';
const PK_REMOVE = 14;
// PkRoleEnum: instalar arquivo, instalar, remover e atualizar pacotes.
const PK_ROLES = [10, 11, PK_REMOVE, 22];
const PK_FLAG_SIMULATE = 1 << 2;
// Escrito pelo unattended-upgrades a cada pacote; ele não apaga no fim.
const AUTO_UPDATE_FILE = '/run/unattended-upgrades.progress';
const AUTO_UPDATE_QUIET = 120;  // segundos sem escrita = terminou
const EXPAND_TIME = 0.30;
const COLLAPSE_TIME = 0.22;

// HIGH e CRITICAL ficam fixas na ilha: não recolhem sozinhas e seguram a fila.
const URGENT = Urgency.HIGH;

class RoseusIslandApplet extends Applet.TextIconApplet {
    constructor(metadata, orientation, panel_height, instanceId) {
        super(orientation, panel_height, instanceId);

        // A ilha é horizontal: painel superior (caso da distro) ou inferior.
        this.setAllowedLayout(Applet.AllowedLayout.HORIZONTAL);

        this._orientation = orientation;
        this._panelHeightHint = panel_height || 27;
        this._destroyed = false;

        // Todas as notificações conhecidas: histórico + atual + pendentes.
        this.notifications = [];
        // Fila pendente (separada do histórico): o que ainda não foi mostrado.
        this._pending = [];
        // Notificação exibida na ilha no momento.
        this._current = null;

        this._island = null;
        this._islandWidth = 0;
        this._islandRadius = RADIUS_COLLAPSED;
        this._islandButtons = [];
        this._geo = { x: 0, y: 0, w: 0, h: 0, r: RADIUS_COLLAPSED };

        this._timerId = 0;
        this._timerPaused = false;
        this._clearing = false;
        this._collapseToken = 0;
        this._menuRequested = false;

        this._traySignalId = 0;
        this._trayRedirect = null;

        // Mídia em reprodução (MPRIS): { bus, title, artist } ou null.
        this._media = null;
        this._mediaSignals = [];
        this._mediaRefreshId = 0;
        this._mediaToken = 0;

        // Instalação em andamento: { percent (ou null), removing } ou null.
        this._progress = null;
        this._progressSignals = [];
        this._progressPaths = [];
        this._progressRefreshId = 0;
        this._progressToken = 0;
        this._autoUpdate = false;
        this._autoMonitor = null;
        this._autoQuietId = 0;

        // Relógio opcional.
        this._clock = null;
        this._clockSignalId = 0;

        this._focusManager = null;
        this._modalPushed = false;
        this._stageCaptureId = 0;

        this._interfaceSettings = new Gio.Settings({ schema_id: 'org.cinnamon.desktop.interface' });

        // Configurações.
        this.settings = new Settings.AppletSettings(this, metadata.uuid, instanceId);
        this.settings.bind("suppressPopups", "suppressPopups", () => this._applySuppression());
        this.settings.bind("ignoreTransientNotifications", "ignoreTransientNotifications");
        this.settings.bind("expandSeconds", "expandSeconds");
        this.settings.bind("showNotificationCount", "showNotificationCount", () => this._updateList());
        this.settings.bind("showMedia", "showMedia", () => this._applyMedia());
        this.settings.bind("showProgress", "showProgress", () => this._applyProgress());
        this.settings.bind("showClock", "showClock", () => this._applyClock());
        this._clockFormatId = this._interfaceSettings.connect('changed::clock-use-24h', () => this._applyClock());
        this.settings.bind("keyOpen", "keyOpen", () => this._setKeybindings());
        this.settings.bind("keyFocus", "keyFocus", () => this._setKeybindings());
        this.settings.bind("keyClear", "keyClear", () => this._setKeybindings());

        // Menu de histórico (mesma estrutura do applet nativo).
        this.menuManager = new PopupMenu.PopupMenuManager(this);
        this.menu = new Applet.AppletPopupMenu(this, orientation);
        this.menuManager.addMenu(this.menu);
        this._buildMenu();
        this.menu.connect('open-state-changed', (menu, open) => {
            if (open) {
                this._releaseIslandModal();
                this._collapseIsland(true);
            } else {
                this._drainTray();
            }
        });

        // Histórico: o tray avisa quando um banner do sistema já apareceu (ou
        // quando os popups globais estão desligados).
        this._traySignalId = Main.messageTray.connect('notify-applet-update',
            (mtray, notification) => this._onNotificationUpdate(notification));

        this._applySuppression();
        this._setKeybindings();
        this._applyMedia();
        this._applyProgress();
        this._applyClock();

        this.actor.add_style_class_name('roseus-island-pill');
        this.actor.connect('scroll-event', (actor, event) => this._onPillScroll(event));
        this.set_applet_icon_symbolic_name('empty-notif');
        this._setPillLabel('');
        this.set_applet_tooltip(_("Notificações"));
    }

    // ---------------------------------------------------------------- menu

    _buildMenu() {
        this._notificationbin = new St.BoxLayout({ vertical: true });

        this.menu_label = new PopupMenu.PopupMenuItem(this._countText(0));
        this.menu_label.actor.reactive = false;
        this.menu_label.actor.can_focus = false;
        this.menu_label.label.add_style_class_name('popup-subtitle-menu-item');

        this.clear_separator = new PopupMenu.PopupSeparatorMenuItem();

        this.clear_action = new PopupMenu.PopupMenuItem(_("Limpar notificações"));
        this.clear_action.connect('activate', () => this._clearAll());
        this.clear_action.actor.hide();

        this._maincontainer = new St.BoxLayout({ vertical: true, name: 'traycontainer' });

        this._scrollview = new St.ScrollView({
            style_class: "vfade",
            x_fill: true,
            y_fill: true,
            y_align: St.Align.START
        });
        this._scrollview.add_actor(this._notificationbin);
        this._scrollview.set_policy(St.PolicyType.NEVER, St.PolicyType.AUTOMATIC);
        this._scrollview.set_clip_to_allocation(true);
        this._maincontainer.add(this._scrollview);

        let vscroll = this._scrollview.get_vscroll_bar();
        vscroll.connect('scroll-start', () => { if (this.menu) this.menu.passEvents = true; });
        vscroll.connect('scroll-stop', () => { if (this.menu) this.menu.passEvents = false; });

        if (this._orientation == St.Side.BOTTOM) {
            this.menu.addMenuItem(this.menu_label);
            this.menu.addActor(this._maincontainer);
            this.menu.addMenuItem(this.clear_separator);
            this.menu.addMenuItem(this.clear_action);
        } else {
            this.menu.addMenuItem(this.clear_action);
            this.menu.addMenuItem(this.clear_separator);
            this.menu.addMenuItem(this.menu_label);
            this.menu.addActor(this._maincontainer);
        }

        this.menu.addSettingsAction(_("Configurações de notificações"), 'notifications');
    }

    // --------------------------------------------------------------- ilha

    _ensureIsland() {
        if (this._island) return;

        this._island = new St.Widget({
            style_class: 'roseus-island',
            reactive: true,
            track_hover: true,
            // Sem can_focus: um St.Widget focável não deixa o foco navegar para os
            // filhos (st_widget_real_navigate_focus); os botões internos são focáveis.
            can_focus: false,
            clip_to_allocation: true,
            accessible_role: Atk.Role.NOTIFICATION
        });

        // Recorta o conteúdo durante a animação (o texto não reflui).
        this._clip = new St.Bin({
            style_class: 'roseus-island-clip',
            clip_to_allocation: true,
            x_fill: false,
            y_fill: false,
            x_align: St.Align.START,
            y_align: St.Align.START
        });

        this._content = new St.BoxLayout({
            vertical: true,
            style_class: 'roseus-island-content'
        });

        this._header = new St.BoxLayout({ style_class: 'roseus-island-header' });

        // Botão do cabeçalho: abre o histórico por clique e por teclado.
        this._headerButton = new St.Button({
            style_class: 'roseus-island-header-button',
            reactive: true,
            track_hover: true,
            can_focus: true,
            accessible_name: _("Abrir histórico de notificações")
        });
        this._headerButton.connect('clicked', () => this._openMenu());

        // O espaçamento do cabeçalho é do tema (classe), não inline.
        let headerInner = new St.BoxLayout({ x_expand: true, style_class: 'roseus-island-heading' });

        this._bellIcon = new St.Icon({
            icon_name: 'normal-notif',
            icon_type: St.IconType.SYMBOLIC,
            style_class: 'roseus-island-bell'
        });

        this._headerTitle = new St.Label({
            style_class: 'roseus-island-title',
            text: _("Notificação")
        });
        this._headerTitle.clutter_text.ellipsize = Pango.EllipsizeMode.END;

        this._nav = new St.BoxLayout({ style_class: 'roseus-island-nav' });
        this._prevButton = this._makeNavButton('go-previous-symbolic', _("Notificação anterior"), -1);
        this._indicator = new St.Label({ style_class: 'roseus-island-indicator', text: '' });
        this._nextButton = this._makeNavButton('go-next-symbolic', _("Próxima notificação"), 1);

        this._nav.add(this._prevButton, { y_align: St.Align.MIDDLE, y_fill: false });
        this._nav.add(this._indicator, { y_align: St.Align.MIDDLE, y_fill: false });
        this._nav.add(this._nextButton, { y_align: St.Align.MIDDLE, y_fill: false });

        headerInner.add(this._bellIcon, { y_align: St.Align.MIDDLE, y_fill: false });
        headerInner.add(this._headerTitle, { x_expand: true, x_fill: true, y_align: St.Align.MIDDLE, y_fill: false });
        this._headerButton.set_child(headerInner);

        this._header.add(this._headerButton, { x_expand: true, x_fill: true, y_align: St.Align.MIDDLE, y_fill: false });
        this._header.add(this._nav, { y_align: St.Align.MIDDLE, y_fill: false });

        this._body = new St.BoxLayout({ vertical: true, style_class: 'roseus-island-body' });

        this._content.add(this._header);
        this._content.add(this._body);

        this._clip.set_child(this._content);
        this._island.add_actor(this._clip);
        this._island.hide();

        this._islandButtons = [this._headerButton, this._prevButton, this._nextButton];

        this._island.connect('notify::hover', () => {
            if (!this._island) return;
            if (this._island.hover) this._pauseTimer();
            else if (!this._modalPushed) this._resumeTimer();
        });
        this._island.connect('button-release-event', (actor, event) => this._onIslandButtonRelease(event));
        this._island.connect('key-press-event', (actor, event) => this._onIslandKeyPress(event));
        // Se o ator for destruído por fora, o pushModal do Main já solta o modal;
        // aqui só zeramos o estado para não chamar popModal duas vezes.
        this._island.connect('destroy', () => {
            this._island = null;
            this._modalPushed = false;
            if (this._stageCaptureId) {
                global.stage.disconnect(this._stageCaptureId);
                this._stageCaptureId = 0;
            }
        });

        Main.layoutManager.addChrome(this._island, { affectsStruts: false, visibleInFullscreen: true });

        this._focusManager = St.FocusManager.get_for_stage(global.stage);
        this._focusManager.add_group(this._island);
    }

    _makeNavButton(iconName, accessibleName, direction) {
        let button = new St.Button({
            style_class: 'roseus-island-nav-button',
            reactive: true,
            track_hover: true,
            can_focus: true,
            accessible_name: accessibleName
        });
        button.child = new St.Icon({
            icon_name: iconName,
            icon_type: St.IconType.SYMBOLIC,
            icon_size: 14
        });
        button.connect('clicked', () => this._step(direction));
        return button;
    }

    _panelHeight() {
        if (this.panel && this.panel.height) return this.panel.height;
        return this._panelHeightHint || 27;
    }

    _pillRect() {
        let [x, y] = this.actor.get_transformed_position();
        let w = this.actor.get_width();
        let h = this.actor.get_height();
        if (!(w > 0)) w = 64;
        if (!(h > 0)) h = this._panelHeight();
        return { x: Math.round(x), y: Math.round(y), w: Math.round(w), h: Math.round(h) };
    }

    _currentGeometry() {
        let [x, y] = this._island.get_transformed_position();
        return {
            x: x,
            y: y,
            w: this._island.get_width(),
            h: this._island.get_height(),
            r: this._islandRadius
        };
    }

    _monitor() {
        return Main.layoutManager.findMonitorForActor(this.actor) || Main.layoutManager.primaryMonitor;
    }

    _computeWidth() {
        let monitor = this._monitor();
        // Em telas pequenas a largura cheia cobriria as abas do navegador.
        let limit = Math.max(320, Math.round(monitor.width * 0.34));
        return Math.max(220, Math.min(MAX_WIDTH, limit, monitor.width - SCREEN_MARGIN));
    }

    _targetGeometry(width) {
        let monitor = this._monitor();
        let pill = this._pillRect();
        let panelH = this._panelHeight();
        let W = width || this._computeWidth();

        this._content.set_width(W);

        // A altura natural do conteúdo já inclui o cabeçalho de 27px (faixa do
        // painel) e o padding inferior do tema.
        let [, contentH] = this._content.get_preferred_height(W);
        if (!(contentH > 0)) contentH = 120;

        let H = Math.round(contentH);
        H = Math.min(H, Math.round(monitor.height * 0.5));
        H = Math.max(H, panelH + 24);

        let x = Math.round(pill.x + pill.w / 2 - W / 2);
        x = Math.max(monitor.x + 8, Math.min(x, monitor.x + monitor.width - W - 8));
        let y = (this._orientation === St.Side.BOTTOM)
            ? Math.round(monitor.y + monitor.height - H)
            : Math.round(monitor.y);

        return { x: x, y: y, w: W, h: H, r: RADIUS_EXPANDED };
    }

    _applyGeometry(geo) {
        if (!this._island) return;
        this._island.set_position(Math.round(geo.x), Math.round(geo.y));
        this._island.set_size(Math.max(1, Math.round(geo.w)), Math.max(1, Math.round(geo.h)));
        // O St 6.4 só entende border-radius: as longhands de canto caem no
        // parser de borda e são ignoradas.
        this._island.set_style('border-radius: 0 0 ' + Math.round(geo.r) + 'px ' + Math.round(geo.r) + 'px;');
        this._islandRadius = geo.r;
    }

    _stopGeometryTween() {
        Tweener.removeTweens(this._geo);
    }

    _animateGeometry(from, to, time, onComplete) {
        Tweener.removeTweens(this._geo);

        this._geo.x = from.x;
        this._geo.y = from.y;
        this._geo.w = from.w;
        this._geo.h = from.h;
        this._geo.r = (typeof from.r === 'number') ? from.r : RADIUS_COLLAPSED;
        this._applyGeometry(this._geo);

        Tweener.addTween(this._geo, {
            x: to.x,
            y: to.y,
            w: to.w,
            h: to.h,
            r: to.r,
            time: time,
            transition: 'easeOutCubic',
            onUpdate: () => this._applyGeometry(this._geo),
            onComplete: onComplete,
            onCompleteScope: this
        });
    }

    _animationsEnabled() {
        if (Main.animations_enabled === false) return false;
        if (Main.wm && Main.wm.desktop_effects_menus === false) return false;
        return true;
    }

    // ----------------------------------------------------- formatação

    _findCloseButton(notification) {
        if (!notification._table) return null;
        let children = notification._table.get_children();
        for (let i = 0; i < children.length; i++) {
            let child = children[i];
            if (!(child instanceof St.Button)) continue;
            let inner = child.child;
            if (!inner && child.get_child) inner = child.get_child();
            if (inner instanceof St.Icon && inner.icon_name === 'window-close') return child;
        }
        return null;
    }

    _setScrollArea(n, inIsland) {
        if (!n._scrollArea) return;
        n._scrollArea.vscrollbar_policy = inIsland ? St.PolicyType.AUTOMATIC : St.PolicyType.NEVER;
        n._scrollArea.enable_mouse_scrolling = inIsland;
        if (typeof n._scrollArea.set_enable_mouse_scrolling === 'function')
            n._scrollArea.set_enable_mouse_scrolling(inIsland);
    }

    _bindCloseButton(n) {
        let close = n._roseusCloseButton || this._findCloseButton(n);
        if (!close) return null;
        n._roseusCloseButton = close;
        close.add_style_class_name('roseus-island-close');
        close.can_focus = true;
        close.accessible_name = _("Fechar notificação");
        // Contraste AA: o nativo nasce com 128 e escurece ainda mais no hover.
        close.opacity = 255;
        if (!n._roseusCloseHover) {
            n._roseusCloseHover = close.connect('notify::hover', () => { close.opacity = 255; });
        }
        return close;
    }

    _formatInIsland(n, width) {
        let wc = Math.max(120, width - SIDE_PADDING * 2);

        n.actor.remove_style_class_name('notification-applet-padding');
        // A largura vai na tabela: o tema fixa #notification em 34em e o St
        // não aceita width:auto.
        if (n._table) n._table.width = wc;

        if (n._timeLabel) {
            n._timeLabel.show();
            n._timeLabel.add_style_class_name('roseus-island-time');
            n._timeLabel.set_text(this._relativeTime(n._timestamp));
        }

        this._bindCloseButton(n);

        if (n._actionArea) {
            let children = n._actionArea.get_children();
            for (let i = 0; i < children.length; i++) {
                let button = children[i];
                if (!(button instanceof St.Button)) continue;
                button.can_focus = true;
                if (!button.accessible_name && typeof button.label === 'string')
                    button.accessible_name = button.label;
            }
        }

        n._roseusScrollBar = n._scrollArea ? n._scrollArea.get_vscroll_bar() : null;

        this._connectIslandClick(n);
        this._setScrollArea(n, true);
    }

    // Clique no corpo da notificação dentro da ilha abre o histórico. Os atores
    // reativos de dentro (tabela, scrollview) recebem o evento antes da ilha.
    _connectIslandClick(n) {
        this._disconnectIslandClick(n);
        let targets = [];
        if (n._table) targets.push(n._table);
        if (n._scrollArea) targets.push(n._scrollArea);
        if (n._icon) targets.push(n._icon);
        n._roseusIslandSignals = [];
        for (let i = 0; i < targets.length; i++) {
            let id = targets[i].connect('button-release-event', (actor, event) => {
                if (event.get_button() !== 1) return Clutter.EVENT_PROPAGATE;
                this._openMenu();
                return Clutter.EVENT_STOP;
            });
            n._roseusIslandSignals.push([targets[i], id]);
        }
    }

    _disconnectIslandClick(n) {
        let list = (n && n._roseusIslandSignals) || [];
        for (let i = 0; i < list.length; i++)
            list[i][0].disconnect(list[i][1]);
        if (n) n._roseusIslandSignals = null;
    }

    _detachFromIsland(n) {
        this._disconnectIslandClick(n);
        let node = n && n._roseusIslandNode;
        if (node && this._body && node.get_parent() === this._body)
            this._body.remove_child(node);
        if (n) n._roseusIslandNode = null;
    }

    // Descarta a tabela quando a notificação morre: ela está fora do ator (e
    // fora do St.Button), então actor.destroy() não a levaria embora.
    _discardIslandNode(n) {
        this._disconnectIslandClick(n);
        let node = n && n._roseusIslandNode;
        if (!node) return;
        n._roseusIslandNode = null;
        if (node.get_parent()) node.unparent();
        if (node !== n.actor) node.destroy();
    }

    _formatInHistory(n) {
        this._disconnectIslandClick(n);
        // Devolve a tabela ao St.Button da notificação: no histórico o clique
        // no corpo volta a abrir o app (comportamento nativo).
        if (n._table && n._table.get_parent() !== n.actor) {
            // Solta do pai atual antes: o set_child do St.Button exige filho sem pai.
            if (n._table.get_parent()) n._table.unparent();
            n.actor.set_child(n._table);
        }
        n._roseusIslandNode = null;
        n.actor.reactive = true;
        n.actor.add_style_class_name('notification-applet-padding');
        n.actor.width = -1;
        if (n._table) n._table.width = -1;

        if (n._timeLabel) {
            n._timeLabel.show();
            n._timeLabel.remove_style_class_name('roseus-island-time');
            n._timeLabel.set_text(this._timeify(n._timestamp));
        }

        let close = n._roseusCloseButton || this._findCloseButton(n);
        if (close) {
            n._roseusCloseButton = close;
            close.remove_style_class_name('roseus-island-close');
            close.can_focus = true;
            close.accessible_name = _("Fechar notificação");
            close.opacity = 255;
        }

        this._setScrollArea(n, false);
    }

    _collectIslandButtons(n) {
        let buttons = [this._headerButton, this._prevButton, this._nextButton];
        if (!n) return buttons;

        let close = this._bindCloseButton(n);
        if (close) buttons.push(close);
        if (n._roseusScrollBar) buttons.push(n._roseusScrollBar);

        if (n._actionArea) {
            let children = n._actionArea.get_children();
            for (let i = 0; i < children.length; i++) {
                if (children[i] instanceof St.Button) buttons.push(children[i]);
            }
        }

        return buttons;
    }

    _focusables() {
        let list = [];
        if (this._headerButton && this._headerButton.visible) list.push(this._headerButton);
        if (this._nav && this._nav.visible) {
            if (this._prevButton && this._prevButton.visible) list.push(this._prevButton);
            if (this._nextButton && this._nextButton.visible) list.push(this._nextButton);
        }

        let n = this._current;
        if (n) {
            let close = n._roseusCloseButton;
            if (close && close.visible) list.push(close);

            if (n._actionArea) {
                let children = n._actionArea.get_children();
                for (let i = 0; i < children.length; i++) {
                    if (children[i] instanceof St.Button && children[i].visible && children[i].can_focus)
                        list.push(children[i]);
                }
            }
        }
        return list;
    }

    _urgencyIcon(urgency) {
        switch (urgency) {
        case Urgency.LOW:
            return 'low-notif';
        case Urgency.CRITICAL:
            return 'critical-notif';
        default:
            return 'normal-notif';
        }
    }

    _updateHeader(n) {
        let title = (n.source && n.source.title) ? n.source.title : _("Notificação");
        this._headerTitle.set_text(title);
        this._bellIcon.icon_name = this._urgencyIcon(n.urgency);
        if (n.urgency === Urgency.CRITICAL)
            this._island.add_style_class_name('roseus-island-critical');
        else
            this._island.remove_style_class_name('roseus-island-critical');
    }

    _updateAccessibleName(n) {
        let body = '';
        if (n._bodyUrlHighlighter && n._bodyUrlHighlighter._text)
            body = n._bodyUrlHighlighter._text;
        let name = n.title ? n.title : _("Notificação");
        if (body) name += ". " + body;
        this._island.accessible_name = name;
    }

    _isUrgent(n) {
        return !!n && n.urgency >= URGENT;
    }

    _isIgnoredTransient(n) {
        return !!n && this.ignoreTransientNotifications && n.isTransient;
    }

    // ------------------------------------------------------- notificações

    _register(n) {
        if (!n || this.notifications.indexOf(n) !== -1) return;
        this.notifications.push(n);
        n.connect('destroy', (notification) => this._onNotificationDestroyed(notification));
        n.connect('scrolling-changed', (notification, scrolling) => {
            if (this.menu) this.menu.passEvents = scrolling;
        });
    }

    _addToHistory(n) {
        if (!n || n._destroyed || this._isIgnoredTransient(n)) return;
        this._register(n);
        this._formatInHistory(n);
        if (n.actor.get_parent() !== this._notificationbin) {
            if (n.actor.get_parent()) n.actor.unparent();
            this._notificationbin.add_actor(n.actor);
        }
        n.actor._parent_container = this._notificationbin;
        n._inNotificationBin = true;
        this._updateList();
    }

    // Aposenta a notificação atual: transitórias ignoradas somem sem histórico.
    _retire(n) {
        if (!n || n._destroyed) return;
        if (this._isIgnoredTransient(n)) {
            this._discardIslandNode(n);
            n.destroy(NotificationDestroyedReason.DISMISSED);
            return;
        }
        this._addToHistory(n);
    }

    // Só marca para histórico: chamado quando o tray já exibiu o banner do
    // sistema ou quando display-notifications está desligado.
    _onNotificationUpdate(notification) {
        let tray = Main.messageTray;
        // 6.4 (caminho desabilitado) deixa this._notification apontando para a
        // notificação emitida; limpa a referência morta.
        if (tray._notification === notification && tray._notificationState === MessageTray.State.HIDDEN)
            tray._notification = null;

        if (this._destroyed || !notification || notification._destroyed) return;

        if (this._current === notification) {
            this._refreshCurrent(notification);
            this._updateList();
            return;
        }
        if (this._pending.indexOf(notification) !== -1) {
            this._updateList();
            return;
        }
        if (this._isIgnoredTransient(notification)) return;

        this._addToHistory(notification);
        this._updateList();
    }

    _onNotificationDestroyed(notification) {
        if (this._destroyed) return;

        let index = this.notifications.indexOf(notification);
        if (index !== -1) this.notifications.splice(index, 1);
        let pendingIndex = this._pending.indexOf(notification);
        if (pendingIndex !== -1) this._pending.splice(pendingIndex, 1);

        let wasCurrent = (this._current === notification);
        if (wasCurrent) this._current = null;
        this._discardIslandNode(notification);

        if (!this._clearing && wasCurrent) {
            // Última destruída: solta o modal e segue para a próxima pendente.
            this._releaseIslandModal();
            this._stopTimer();
            if (!this._presentPending())
                this._collapseIsland(false);
        }

        this._updateList();
    }

    _playSound(notification) {
        if (!notification.silent || notification.urgency >= Urgency.HIGH)
            Main.soundManager.play('notification');
    }

    _refreshCurrent(n) {
        if (!n || n._destroyed || !this._island || !this._island.visible) return;
        let W = this._islandWidth || this._computeWidth();
        this._formatInIsland(n, W);
        this._islandButtons = this._collectIslandButtons(n);
        this._updateHeader(n);
        this._updateAccessibleName(n);
        this._updateNav();

        // O conteúdo pode ter crescido (texto/novos botões).
        let target = this._targetGeometry(W);
        this._applyGeometry({ x: this._island.x, y: this._island.y, w: target.w, h: target.h, r: this._islandRadius });
        if (!this._timerPaused) this._startTimer();
    }

    _showInIsland(notification, animate) {
        if (this._destroyed || !notification || notification._destroyed) return;

        this._collapseToken++;
        this._stopGeometryTween();
        this._stopTimer();
        this._ensureIsland();

        let previous = this._current;
        if (previous && previous !== notification) {
            this._current = null;
            this._retire(previous);
        }

        let pendingIndex = this._pending.indexOf(notification);
        if (pendingIndex !== -1) this._pending.splice(pendingIndex, 1);

        this._current = notification;
        this._register(notification);

        let W = this._computeWidth();
        let wasVisible = this._island.visible;
        let start = wasVisible ? this._currentGeometry() : this._pillRect();
        // A pill não tem raio próprio: sem isto o tween receberia r=undefined
        // (o Tweener ignora a propriedade e o St recebe NaNpx).
        if (typeof start.r !== 'number') start.r = RADIUS_COLLAPSED;

        // Só a tabela (#notification) vai para a ilha, fora do St.Button da
        // notificação: assim o clique no corpo não dispara a ação padrão nem
        // destrói a notificação; os botões de ação e o de fechar continuam reais.
        let node = notification._table || notification.actor;
        global.reparentActor(node, this._body);
        notification._roseusIslandNode = node;
        // Largura fixa (W - 2*14): não deixa o BoxLayout esticar o ator.
        this._body.child_set(node, {
            x_fill: false,
            x_align: St.Align.MIDDLE,
            y_fill: false,
            y_align: St.Align.START
        });

        this._formatInIsland(notification, W);
        this._islandWidth = W;
        this._islandButtons = this._collectIslandButtons(notification);
        this._updateHeader(notification);
        this._updateAccessibleName(notification);
        this._updateNav();
        this._setFullscreenVisibility(notification);

        // Som como no nativo, uma vez por notificação.
        if (!notification._roseusShown) {
            notification._roseusShown = true;
            this._playSound(notification);
        }

        let target = this._targetGeometry(W);
        this._island.show();
        this._updateList();

        if ((animate || !wasVisible) && this._animationsEnabled())
            this._animateGeometry(start, target, EXPAND_TIME, () => this._startTimer());
        else {
            this._applyGeometry(target);
            this._startTimer();
        }
    }

    // O nativo mostra o banner em fullscreen para CRITICAL ou quando a opção
    // fullscreen-notifications está ligada; a ilha segue a mesma regra.
    _setFullscreenVisibility(n) {
        let tray = Main.messageTray;
        let fullscreen = n.urgency === Urgency.CRITICAL;
        if (!fullscreen && tray.settings && typeof tray.settings.get_boolean === 'function')
            fullscreen = tray.settings.get_boolean('fullscreen-notifications');

        let chrome = Main.layoutManager._chrome;
        if (chrome && typeof chrome.modifyActorParams === 'function')
            chrome.modifyActorParams(this._island, { visibleInFullscreen: fullscreen });
    }

    _collapseIsland(immediate) {
        if (!this._island || !this._island.visible) {
            this._releaseIslandModal();
            return;
        }

        this._releaseIslandModal();
        if (this.menu && this.menu.isOpen) immediate = true;

        this._stopTimer();
        this._timerPaused = false;

        let notification = this._current;
        let token = ++this._collapseToken;
        let finish = () => {
            if (this._collapseToken !== token) return;
            this._finishCollapse(notification);
        };

        let pill = this._pillRect();
        let end = { x: pill.x, y: pill.y, w: pill.w, h: pill.h, r: RADIUS_COLLAPSED };

        if (immediate || !this._animationsEnabled()) {
            this._stopGeometryTween();
            this._applyGeometry(end);
            finish();
            return;
        }

        this._animateGeometry(this._currentGeometry(), end, COLLAPSE_TIME, finish);
    }

    _finishCollapse(notification) {
        if (this._destroyed) return;
        this._current = null;

        if (this._island) {
            this._island.hide();
            this._island.remove_style_class_name('roseus-island-critical');
        }

        // Foco de teclado que ficou na ilha não pode continuar preso num ator
        // escondido (o caminho modal já devolve o foco no popModal).
        let focus = global.stage.get_key_focus();
        if (focus && this._island && this._island.contains(focus))
            global.stage.set_key_focus(null);

        if (notification && !notification._destroyed) this._retire(notification);
        this._detachFromIsland(notification);

        this._updateList();

        // Drena a fila pendente, a menos que o histórico esteja aberto ou a
        // limpeza esteja em andamento.
        if (this._clearing) return;
        if (this._menuRequested || (this.menu && this.menu.isOpen)) return;
        this._pullTrayQueue();
        this._presentPending();
    }

    _step(direction) {
        let total = this.notifications.length;
        if (total < 2 || !this._current) return;

        let index = this.notifications.indexOf(this._current);
        if (index === -1) index = total - 1;

        let next = index + direction;
        if (next < 0 || next >= total) return;

        this._showInIsland(this.notifications[next], false);
    }

    // ------------------------------------------------------------- timer

    _startTimer() {
        this._stopTimer();
        this._timerPaused = false;

        if (this._destroyed || !this._island || !this._island.visible || !this._current) return;
        // HIGH/CRITICAL ficam fixas: nada de timer, nada de piscar.
        if (this._isUrgent(this._current)) return;
        if (this._modalPushed) return;
        if (this.menu && this.menu.isOpen) return;

        let seconds = Math.max(2, this.expandSeconds || 6);
        this._timerId = Mainloop.timeout_add(seconds * 1000, () => {
            this._timerId = 0;
            this._onTimerFired();
            return false;
        });
    }

    _onTimerFired() {
        if (!this._island || !this._island.visible || !this._current) return;

        // Botões reativos dentro da ilha derrubam o hover do pai; nesse caso
        // olhamos o ponteiro de verdade e reagendamos uma única vez.
        if (this._pointerInsideIsland() || this._pointerInsidePill()) {
            this._timerId = Mainloop.timeout_add(1000, () => {
                this._timerId = 0;
                this._onTimerFired();
                return false;
            });
            return;
        }

        if (this._isUrgent(this._current)) return;
        this._advance();
    }

    // O timer avançou: a atual vai para o histórico e a próxima pendente entra
    // no lugar, sem fechar/abrir a ilha.
    _advance() {
        let previous = this._current;
        this._current = null;
        this._releaseIslandModal();
        this._stopTimer();
        if (previous) {
            this._retire(previous);
            this._detachFromIsland(previous);
        }

        this._pullTrayQueue();
        if (!this._presentPending())
            this._collapseIsland(false);
    }

    _stopTimer() {
        if (!this._timerId) return;
        Mainloop.source_remove(this._timerId);
        this._timerId = 0;
    }

    _pauseTimer() {
        this._stopTimer();
        this._timerPaused = true;
    }

    _resumeTimer() {
        if (!this._timerPaused) return;
        this._startTimer();
    }

    _pointerInsideIsland() {
        if (!this._island || !this._island.visible) return false;
        let [x, y] = global.get_pointer();
        let [ix, iy] = this._island.get_transformed_position();
        let w = this._island.get_width();
        let h = this._island.get_height();
        return x >= ix && x <= ix + w && y >= iy && y <= iy + h;
    }

    _pointerInsidePill() {
        let [x, y] = global.get_pointer();
        let [px, py] = this.actor.get_transformed_position();
        let w = this.actor.get_width();
        let h = this.actor.get_height();
        return x >= px && x <= px + w && y >= py && y <= py + h;
    }

    // --------------------------------------------------- fila e supressão

    _trayCompatible(tray) {
        return !!tray &&
            Array.isArray(tray._notificationQueue) &&
            typeof tray._showNotification === 'function' &&
            typeof tray._updateState === 'function' &&
            typeof tray._busy === 'boolean' &&
            MessageTray.State && typeof MessageTray.State.HIDDEN === 'number';
    }

    _isRoleProvider() {
        return AppletManager.get_role_provider(AppletManager.Roles.NOTIFICATIONS) === this;
    }

    _installTrayRedirect() {
        if (this._trayRedirect) return true;
        let tray = Main.messageTray;
        if (!this._isRoleProvider() || !this._trayCompatible(tray)) return false;

        let redirect = { tray: tray, original: tray._showNotification, wrapper: null };
        redirect.wrapper = () => this._onTrayShowNotification(redirect);
        this._trayRedirect = redirect;
        tray._showNotification = redirect.wrapper;
        return true;
    }

    _restoreTrayRedirect() {
        let redirect = this._trayRedirect;
        if (!redirect) return;
        if (redirect.tray._showNotification === redirect.wrapper)
            redirect.tray._showNotification = redirect.original;
        this._trayRedirect = null;
    }

    _intercepts(tray) {
        if (this._destroyed || !this.suppressPopups || !this._isRoleProvider()) return false;
        if (!this._trayCompatible(tray)) return false;
        // Popups globais desligados: o tray entrega só o histórico, não banner.
        if (tray._notificationsEnabled === false) return false;
        // Overview/expo ou banner do sistema em cima: comportamento nativo.
        if (tray._locked) return false;
        if (tray._notificationState !== MessageTray.State.HIDDEN) return false;
        return true;
    }

    // Substitui Main.messageTray._showNotification nesta instância. Quando o
    // tray quer mostrar um banner, a fila é transferida para a ilha; fora das
    // condições acima o método original roda como sempre.
    _onTrayShowNotification(redirect) {
        let tray = redirect.tray;
        if (!this._intercepts(tray)) {
            redirect.original.call(tray);
            return;
        }

        // Referência morta do caminho desabilitado do 6.4.
        if (tray._notification && tray._notificationState === MessageTray.State.HIDDEN)
            tray._notification = null;

        if (tray._notificationQueue.length === 0) return;

        this._drainTray();
    }

    // Move da _notificationQueue do tray para a fila pendente do applet.
    // Respeita _busy (só CRITICAL passa) e nunca mostra histórico antigo.
    _pullTrayQueue() {
        let tray = Main.messageTray;
        if (!this._intercepts(tray)) return [];

        let queue = tray._notificationQueue;
        let pulled = [];
        while (queue.length > 0) {
            let next = queue[0];
            if (!next || next._destroyed) {
                queue.shift();
                continue;
            }
            if (tray._busy && next.urgency < Urgency.CRITICAL) break;
            queue.shift();
            this._queuePending(next);
            pulled.push(next);
        }
        return pulled;
    }

    _drainTray() {
        let pulled = this._pullTrayQueue();
        if (!pulled.length) {
            this._presentPending();
            return false;
        }
        // O lote pode trazer mais de uma: maior urgência primeiro e, dentro
        // dela, a mais recente ("preferir mais recente ao chegar").
        let preferred = pulled[0];
        for (let i = 1; i < pulled.length; i++) {
            let n = pulled[i];
            if (n.urgency > preferred.urgency ||
                (n.urgency === preferred.urgency && n._timestamp > preferred._timestamp))
                preferred = n;
        }
        this._presentPending(preferred);
        return true;
    }

    _queuePending(n) {
        if (!n || n._destroyed) return;

        if (n === this._current) {
            this._refreshCurrent(n);
            return;
        }
        // Atualização/replaces_id: já pendente, sem duplicar.
        if (this._pending.indexOf(n) !== -1) {
            this._updateList();
            return;
        }
        // Já no histórico: atualiza no lugar, não reapresenta.
        if (n._inNotificationBin) {
            this._register(n);
            this._formatInHistory(n);
            this._updateList();
            return;
        }

        this._register(n);
        this._pending.push(n);
        this._updateList();
    }

    // Mostra a próxima pendente. "preferred" é a que acabou de chegar; sem ela,
    // avança em ordem (FIFO). Se a atual for urgente, a fila fica retida.
    _presentPending(preferred) {
        if (this._destroyed || this._clearing) return false;
        if (this.menu && this.menu.isOpen) return false;
        if (this._isUrgent(this._current)) return false;

        if (!preferred) {
            let tray = Main.messageTray;
            if (tray._busy) preferred = this._pending.find((n) => n.urgency === Urgency.CRITICAL);
            else preferred = this._pending[0];
        }
        if (!preferred || this._pending.indexOf(preferred) === -1) return false;

        this._pending.splice(this._pending.indexOf(preferred), 1);
        this._showInIsland(preferred, false);
        return true;
    }

    _applySuppression() {
        if (this._destroyed) return;
        if (this.suppressPopups) {
            this._installTrayRedirect();
            this._drainTray();
            return;
        }
        this._restoreTrayRedirect();
        // O que já foi interceptado continua sendo nosso: mostra ou arquiva.
        this._presentPending();
    }

    _setKeybindings() {
        let openName = "roseus-island-open-" + this.instance_id;
        let focusName = "roseus-island-focus-" + this.instance_id;
        let clearName = "roseus-island-clear-" + this.instance_id;

        Main.keybindingManager.removeHotKey(openName);
        Main.keybindingManager.removeHotKey(focusName);
        Main.keybindingManager.removeHotKey(clearName);

        if (this.keyOpen)
            Main.keybindingManager.addHotKey(openName, this.keyOpen, () => this._openMenu());
        if (this.keyFocus)
            Main.keybindingManager.addHotKey(focusName, this.keyFocus, () => this._focusIsland());
        if (this.keyClear)
            Main.keybindingManager.addHotKey(clearName, this.keyClear, () => this._clearAll());
    }

    // ------------------------------------------------------ foco / modal

    _focusIsland() {
        // Sem ilha aberta, o atalho cai no menu de histórico.
        if (!this._island || !this._island.visible || !this._current) {
            this._openMenu();
            return;
        }
        if (this._modalPushed) {
            this._focusFirst();
            return;
        }
        if (!Main.pushModal(this._island)) return;

        this._modalPushed = true;
        this._pauseTimer();
        this._stageCaptureId = global.stage.connect('captured-event',
            (actor, event) => this._onStageCaptured(event));
        this._focusFirst();
    }

    _focusFirst() {
        let list = this._focusables();
        if (list.length) list[0].grab_key_focus();
        else this._island.grab_key_focus();
    }

    _releaseIslandModal() {
        if (!this._modalPushed) return;
        this._modalPushed = false;
        if (this._stageCaptureId) {
            global.stage.disconnect(this._stageCaptureId);
            this._stageCaptureId = 0;
        }
        if (this._island)
            Main.popModal(this._island);
    }

    _pointInIsland(x, y) {
        if (!this._island) return false;
        let [ix, iy] = this._island.get_transformed_position();
        return x >= ix && x <= ix + this._island.get_width() &&
               y >= iy && y <= iy + this._island.get_height();
    }

    _onStageCaptured(event) {
        if (!this._modalPushed) return Clutter.EVENT_PROPAGATE;
        if (event.type() !== Clutter.EventType.BUTTON_PRESS) return Clutter.EVENT_PROPAGATE;
        let [x, y] = event.get_coords();
        if (this._pointInIsland(x, y)) return Clutter.EVENT_PROPAGATE;

        this._releaseIslandModal();
        this._collapseIsland(false);
        return Clutter.EVENT_STOP;
    }

    _cycleFocus(direction) {
        let list = this._focusables();
        if (!list.length) return false;

        let focus = global.stage.get_key_focus();
        let index = list.indexOf(focus);
        if (index === -1) {
            let child = focus;
            while (child && list.indexOf(child) === -1) child = child.get_parent();
            index = list.indexOf(child);
        }

        let next;
        if (index === -1) next = direction > 0 ? 0 : list.length - 1;
        else next = (index + direction + list.length) % list.length;
        list[next].grab_key_focus();
        return true;
    }

    // --------------------------------------------------------- interação

    _onIslandButtonRelease(event) {
        if (event.get_button() !== 1) return false;

        let source = event.get_source();
        // Ação real (ex.: "Responder") abre o app: o grab modal não pode ficar
        // preso na ilha depois disso.
        let actionArea = this._current ? this._current._actionArea : null;
        if (actionArea && actionArea.contains(source))
            this._releaseIslandModal();

        while (source && source !== this._island) {
            if (this._islandButtons.indexOf(source) !== -1) return false;
            source = source.get_parent();
        }
        if (source !== this._island) return false;

        this._openMenu();
        return true;
    }

    _onIslandKeyPress(event) {
        let symbol = event.get_key_symbol();
        switch (symbol) {
        case Clutter.KEY_Escape:
            this._collapseIsland(false);
            return true;
        case Clutter.KEY_Tab:
        case Clutter.KEY_ISO_Left_Tab:
            this._cycleFocus(symbol === Clutter.KEY_ISO_Left_Tab ? -1 : 1);
            return true;
        case Clutter.KEY_Up:
        case Clutter.KEY_Down:
            this._cycleFocus(symbol === Clutter.KEY_Up ? -1 : 1);
            return true;
        case Clutter.KEY_Left:
            this._step(-1);
            return true;
        case Clutter.KEY_Right:
            this._step(1);
            return true;
        case Clutter.KEY_Return:
        case Clutter.KEY_KP_Enter:
        case Clutter.KEY_space: {
            // Ativa o botão real só se ele não consumiu a tecla (sem duplicar).
            let focus = global.stage.get_key_focus();
            if (focus instanceof St.Button && focus.visible && this._island.contains(focus)) {
                focus.emit('clicked');
                return true;
            }
            return false;
        }
        }
        return false;
    }

    _openMenu() {
        this._releaseIslandModal();
        this._menuRequested = true;
        this._collapseIsland(true);
        this._menuRequested = false;
        this._refreshTimes();
        if (this.menu) this.menu.toggle();
    }

    on_applet_clicked(event) {
        this._openMenu();
    }

    on_btn_open_system_settings_clicked() {
        Util.spawnCommandLine("cinnamon-settings notifications");
    }

    _clearAll() {
        this._clearing = true;
        this._releaseIslandModal();
        this._stopTimer();

        let list = this.notifications.slice();
        this.notifications = [];
        this._pending = [];
        this._current = null;

        for (let i = list.length - 1; i >= 0; i--) {
            let n = list[i];
            if (!n) continue;
            this._discardIslandNode(n);
            if (!n._destroyed) n.destroy(NotificationDestroyedReason.DISMISSED);
        }

        // A tabela da notificação atual fica fora do ator destruído: esvazia a ilha.
        let left = this._body ? this._body.get_children().slice() : [];
        for (let i = 0; i < left.length; i++)
            this._body.remove_child(left[i]);

        if (this._island && this._island.visible) this._collapseIsland(true);

        this._clearing = false;
        this._updateList();
    }

    // ---------------------------------------------------------- aparência

    _countText(count) {
        if (count === 0) return _("Nenhuma notificação");
        return ngettext("%d notificação", "%d notificações", count).format(count);
    }

    // A pill tem largura mínima, e o ator encosta os filhos à esquerda. Sem
    // texto, o ícone ocupa a folga toda e fica no centro.
    _setPillLabel(text) {
        this.set_applet_label(text);
        this.actor.child_set(this._applet_icon_box, {
            expand: text === '', x_fill: false, x_align: St.Align.MIDDLE
        });
    }

    _updateList() {
        if (this._destroyed) return;

        let count = this.notifications.length;

        this.actor.show();
        this._updateIcon();

        let parts = [];
        if (this._clock) parts.push(this._clock.get_clock().trim());
        if (this.showNotificationCount && count > 0) parts.push(String(count));
        if (this._progress || this._autoUpdate) parts.push(this._progressText());
        if (this._media) parts.push((this._media.playing ? '♪ ' : '⏸ ') + this._ellipsize(this._media.title, MEDIA_CHARS));
        this._setPillLabel(parts.join('   '));
        let tips = [];
        if (this._progress || this._autoUpdate) tips.push(this._progressTooltip());
        if (this._media) tips.push(this._mediaTooltip());
        this.set_applet_tooltip(tips.join('\n') || _("Notificações"));

        if (this.menu_label) this.menu_label.label.set_text(this._countText(count));
        if (this.clear_action) this.clear_action.actor.visible = count > 0;
        if (this._notificationbin) this._notificationbin.queue_relayout();

        this._updateNav();
    }

    // -------------------------------------------------------------- mídia
    //
    // A pill mostra o que está tocando. Clique do meio pausa; a roda do mouse
    // troca de faixa. Tudo assíncrono: um player travado não trava o painel.

    _applyMedia() {
        this._stopMedia();
        if (this.showMedia) {
            let bus = Gio.DBus.session;
            let changed = () => this._queueMediaRefresh();
            this._mediaSignals = [
                bus.signal_subscribe(null, 'org.freedesktop.DBus.Properties', 'PropertiesChanged',
                    MPRIS_PATH, MPRIS_PLAYER, Gio.DBusSignalFlags.NONE, changed),
                bus.signal_subscribe('org.freedesktop.DBus', 'org.freedesktop.DBus',
                    'NameOwnerChanged', '/org/freedesktop/DBus', 'org.mpris.MediaPlayer2',
                    Gio.DBusSignalFlags.MATCH_ARG0_NAMESPACE, changed)
            ];
            this._queueMediaRefresh();
        }
        this._updateList();
    }

    _stopMedia() {
        for (let id of this._mediaSignals) Gio.DBus.session.signal_unsubscribe(id);
        this._mediaSignals = [];
        if (this._mediaRefreshId) Mainloop.source_remove(this._mediaRefreshId);
        this._mediaRefreshId = 0;
        this._mediaToken++;
        this._media = null;
    }

    _queueMediaRefresh() {
        if (this._mediaRefreshId || this._destroyed) return;
        this._mediaRefreshId = Mainloop.timeout_add(250, () => {
            this._mediaRefreshId = 0;
            this._refreshMedia();
            return false;
        });
    }

    _busCall(name, path, iface, method, args, onReply) {
        Gio.DBus.session.call(name, path, iface, method, args, null,
            Gio.DBusCallFlags.NO_AUTO_START, 2000, null, (bus, result) => {
                let reply = null;
                try {
                    reply = bus.call_finish(result);
                } catch (e) {
                    // Player fechado no meio da consulta: vale como "nada".
                }
                if (onReply) onReply(reply);
            });
    }

    _refreshMedia() {
        let token = ++this._mediaToken;
        this._busCall('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
            'ListNames', null, (reply) => {
                if (this._destroyed || token !== this._mediaToken) return;
                let names = reply ? reply.deep_unpack()[0] : [];
                let players = names.filter((name) => name.startsWith(MPRIS_PREFIX)).sort();
                let left = players.length;
                let found = [];
                if (left === 0) this._setMedia(null);
                players.forEach((bus) => {
                    this._busCall(bus, MPRIS_PATH, 'org.freedesktop.DBus.Properties', 'GetAll',
                        new GLib.Variant('(s)', [MPRIS_PLAYER]), (props) => {
                            if (this._destroyed || token !== this._mediaToken) return;
                            let media = props ? this._parseMedia(bus, props) : null;
                            if (media) found.push(media);
                            if (--left === 0) this._setMedia(this._chooseMedia(found));
                        });
                });
            });
    }

    _parseMedia(bus, reply) {
        let props = reply.deep_unpack()[0];
        let read = (value) => (value && value.deep_unpack) ? value.deep_unpack() : value;
        let status = read(props['PlaybackStatus']);
        if (status !== 'Playing' && status !== 'Paused') return null;
        let metadata = read(props['Metadata']) || {};
        let title = read(metadata['xesam:title']);
        if (typeof title !== 'string' || !title.trim()) return null;
        let artist = read(metadata['xesam:artist']);
        return {
            bus: bus,
            playing: status === 'Playing',
            title: title.trim(),
            artist: Array.isArray(artist) ? artist.join(', ') : ''
        };
    }

    // Quem está tocando; senão, o que tocava e foi pausado, para que o mesmo
    // clique retome. Um player que já abriu pausado não aparece.
    _chooseMedia(found) {
        let playing = found.find((media) => media.playing);
        if (playing) return playing;
        return found.find((media) => this._media && media.bus === this._media.bus) || null;
    }

    _setMedia(media) {
        this._media = media;
        this._updateList();
    }

    _mediaTooltip() {
        let text = this._media.title;
        if (this._media.artist) text += ' — ' + this._media.artist;
        return text + '\n' + _("Clique do meio pausa; a roda do mouse troca de faixa");
    }

    _mediaCommand(method) {
        if (!this._media) return;
        this._busCall(this._media.bus, MPRIS_PATH, MPRIS_PLAYER, method, null, null);
    }

    on_applet_middle_clicked(event) {
        this._mediaCommand('PlayPause');
    }

    _onPillScroll(event) {
        if (!this._media) return Clutter.EVENT_PROPAGATE;
        let direction = event.get_scroll_direction();
        if (direction === Clutter.ScrollDirection.UP) this._mediaCommand('Previous');
        else if (direction === Clutter.ScrollDirection.DOWN) this._mediaCommand('Next');
        return Clutter.EVENT_STOP;
    }

    // ----------------------------------------------------------- andamento
    //
    // Loja de aplicativos: transações do PackageKit, com porcentagem.
    // Atualizações automáticas: o arquivo do unattended-upgrades. Ele instala
    // em lotes e a porcentagem recomeça em cada um, então ela não é mostrada.

    _applyProgress() {
        this._stopProgress();
        if (this.showProgress) {
            let bus = Gio.DBus.system;
            this._progressSignals = [
                bus.signal_subscribe(PK_NAME, PK_NAME, 'TransactionListChanged', null, null,
                    Gio.DBusSignalFlags.NONE, (conn, sender, path, iface, signal, args) => {
                        this._progressPaths = args.deep_unpack()[0];
                        this._queueProgressRefresh();
                    }),
                bus.signal_subscribe(PK_NAME, 'org.freedesktop.DBus.Properties', 'PropertiesChanged',
                    null, PK_TRANSACTION, Gio.DBusSignalFlags.NONE, () => this._queueProgressRefresh())
            ];
            try {
                this._autoMonitor = Gio.File.new_for_path(AUTO_UPDATE_FILE)
                    .monitor_file(Gio.FileMonitorFlags.NONE, null);
                this._autoMonitor.connect('changed', (monitor, file, other, event) => {
                    if (event !== Gio.FileMonitorEvent.DELETED) this._onAutoUpdate();
                });
            } catch (e) {
                global.logWarning('roseus-island: sem aviso das atualizações automáticas: ' + e);
            }
        }
        this._updateList();
    }

    _stopProgress() {
        for (let id of this._progressSignals) Gio.DBus.system.signal_unsubscribe(id);
        this._progressSignals = [];
        this._progressPaths = [];
        if (this._progressRefreshId) Mainloop.source_remove(this._progressRefreshId);
        this._progressRefreshId = 0;
        this._progressToken++;
        this._progress = null;
        if (this._autoMonitor) this._autoMonitor.cancel();
        this._autoMonitor = null;
        if (this._autoQuietId) Mainloop.source_remove(this._autoQuietId);
        this._autoQuietId = 0;
        this._autoUpdate = false;
    }

    _onAutoUpdate() {
        if (this._destroyed) return;
        if (this._autoQuietId) Mainloop.source_remove(this._autoQuietId);
        this._autoQuietId = Mainloop.timeout_add_seconds(AUTO_UPDATE_QUIET, () => {
            this._autoQuietId = 0;
            this._autoUpdate = false;
            this._updateList();
            return false;
        });
        if (this._autoUpdate) return;
        this._autoUpdate = true;
        this._updateList();
    }

    _queueProgressRefresh() {
        if (this._progressRefreshId || this._destroyed) return;
        this._progressRefreshId = Mainloop.timeout_add(500, () => {
            this._progressRefreshId = 0;
            this._refreshProgress();
            return false;
        });
    }

    _refreshProgress() {
        let token = ++this._progressToken;
        let left = this._progressPaths.length;
        let found = null;
        if (left === 0) this._setProgress(null);
        for (let path of this._progressPaths) {
            Gio.DBus.system.call(PK_NAME, path, 'org.freedesktop.DBus.Properties', 'GetAll',
                new GLib.Variant('(s)', [PK_TRANSACTION]), null,
                Gio.DBusCallFlags.NO_AUTO_START, 2000, null, (bus, result) => {
                    let reply = null;
                    try {
                        reply = bus.call_finish(result);
                    } catch (e) {
                        // Transação encerrada no meio da consulta.
                    }
                    if (this._destroyed || token !== this._progressToken) return;
                    if (reply) found = this._parseProgress(reply) || found;
                    if (--left === 0) this._setProgress(found);
                });
        }
    }

    _parseProgress(reply) {
        let props = reply.deep_unpack()[0];
        let read = (name) => props[name] ? Number(props[name].deep_unpack()) : 0;
        let role = read('Role');
        if (!PK_ROLES.includes(role) || (read('TransactionFlags') & PK_FLAG_SIMULATE)) return null;
        let percent = read('Percentage');
        // O PackageKit usa 101 para "não sei".
        return { percent: percent <= 100 ? percent : null, removing: role === PK_REMOVE };
    }

    _setProgress(progress) {
        let old = this._progress;
        if (old === progress || (old && progress && old.percent === progress.percent &&
            old.removing === progress.removing)) return;
        this._progress = progress;
        this._updateList();
    }

    _progressText() {
        let percent = this._progress ? this._progress.percent : null;
        if (percent !== null) return '⟳ ' + percent + '%';
        return '⟳ ' + (this._progress ? _("Instalando") : _("Atualizando"));
    }

    _progressTooltip() {
        if (!this._progress) return _("Atualizações automáticas em andamento");
        return this._progress.removing ? _("Removendo aplicativos") : _("Instalando aplicativos ou atualizações");
    }

    // ------------------------------------------------------------- relógio

    _applyClock() {
        this._stopClock();
        if (this.showClock) {
            this._clock = new CinnamonDesktop.WallClock();
            this._clock.set_format_string(
                this._interfaceSettings.get_boolean('clock-use-24h') ? '%H:%M' : '%l:%M %p');
            this._clockSignalId = this._clock.connect('notify::clock', () => this._updateList());
        }
        this._updateList();
    }

    _stopClock() {
        if (this._clockSignalId) this._clock.disconnect(this._clockSignalId);
        this._clockSignalId = 0;
        this._clock = null;
    }

    _ellipsize(text, limit) {
        let chars = Array.from(text);
        return chars.length > limit ? chars.slice(0, limit - 1).join('') + '…' : text;
    }

    _updateIcon() {
        let count = this.notifications.length;
        if (count === 0) {
            this.set_applet_icon_symbolic_name('empty-notif');
            return;
        }

        let maxUrgency = Urgency.LOW;
        for (let i = 0; i < count; i++) {
            if (this.notifications[i].urgency > maxUrgency)
                maxUrgency = this.notifications[i].urgency;
        }

        switch (maxUrgency) {
        case Urgency.LOW:
            this.set_applet_icon_symbolic_name('low-notif');
            break;
        case Urgency.CRITICAL:
            this.set_applet_icon_symbolic_name('critical-notif');
            break;
        default:
            this.set_applet_icon_symbolic_name('normal-notif');
            break;
        }
    }

    _updateNav() {
        if (!this._nav) return;
        let total = this.notifications.length;
        let index = this._current ? this.notifications.indexOf(this._current) : -1;
        let show = total > 1 && index !== -1;

        this._nav.visible = show;

        if (show) {
            this._indicator.set_text((index + 1) + '/' + total);
            this._indicator.accessible_name = _("Notificação %d de %d").format(index + 1, total);
        }
    }

    _refreshTimes() {
        let len = this.notifications.length;
        for (let i = 0; i < len; i++) {
            let n = this.notifications[i];
            if (!n._timeLabel) continue;
            if (n === this._current)
                n._timeLabel.set_text(this._relativeTime(n._timestamp));
            else
                n._timeLabel.set_text(this._timeify(n._timestamp));
        }
    }

    _relativeTime(date) {
        let diff = Math.floor((new Date().getTime() - date.getTime()) / 1000);
        if (diff <= 15) return _("agora");
        if (diff < 60) return ngettext("há %d s", "há %d s", diff).format(diff);
        if (diff < 3600) {
            let minutes = Math.floor(diff / 60);
            return ngettext("há %d min", "há %d min", minutes).format(minutes);
        }
        if (diff < 86400) {
            let hours = Math.floor(diff / 3600);
            return ngettext("há %d h", "há %d h", hours).format(hours);
        }
        return this._timeify(date);
    }

    _timeify(date) {
        let use24h = this._interfaceSettings.get_boolean('clock-use-24h');
        let str = use24h ? date.toLocaleFormat('%x, %T') : date.toLocaleFormat('%x, %r');

        let diff = Math.floor((new Date().getTime() - date.getTime()) / 1000);
        if (diff <= 15) {
            str += " (" + _("agora mesmo") + ")";
        } else if (diff <= 59) {
            str += " (" + ngettext("há %d segundo", "há %d segundos", diff).format(diff) + ")";
        } else if (diff <= 3540) {
            let minutes = Math.floor(diff / 60);
            str += " (" + ngettext("há %d minuto", "há %d minutos", minutes).format(minutes) + ")";
        }
        return str;
    }

    // ------------------------------------------------------ ciclo de vida

    on_applet_added_to_panel(userEnabled) {
        this._ensureIsland();
        this._updateList();
        // O papel notifications já está travado neste ponto: instala o redirect
        // e drena o que tenha ficado na fila do tray.
        if (this.suppressPopups) {
            this._installTrayRedirect();
            this._drainTray();
        }
    }

    on_orientation_changed(orientation) {
        this._orientation = orientation;
        if (this.menu && typeof this.menu.setArrowSide === 'function')
            this.menu.setArrowSide(orientation);
    }

    on_applet_removed_from_panel(deleteConfig) {
        this._destroyed = true;

        this._releaseIslandModal();
        this._stopTimer();
        this._stopMedia();
        this._stopProgress();
        this._stopClock();
        this._interfaceSettings.disconnect(this._clockFormatId);
        this._stopGeometryTween();
        this._restoreTrayRedirect();

        Main.keybindingManager.removeHotKey("roseus-island-open-" + this.instance_id);
        Main.keybindingManager.removeHotKey("roseus-island-focus-" + this.instance_id);
        Main.keybindingManager.removeHotKey("roseus-island-clear-" + this.instance_id);

        if (this._traySignalId) {
            Main.messageTray.disconnect(this._traySignalId);
            this._traySignalId = 0;
        }

        if (this._focusManager && this._island) {
            this._focusManager.remove_group(this._island);
            this._focusManager = null;
        }

        this._clearing = true;
        let list = this.notifications.slice();
        this.notifications = [];
        this._pending = [];
        this._current = null;

        for (let i = list.length - 1; i >= 0; i--) {
            let n = list[i];
            if (!n) continue;
            this._discardIslandNode(n);
            if (!n._destroyed) n.destroy(NotificationDestroyedReason.DISMISSED);
        }

        if (this._island) {
            Main.layoutManager.removeChrome(this._island);
            this._island.destroy();
            this._island = null;
        }
        this._islandButtons = [];
        this._islandWidth = 0;

        if (this.settings) this.settings.finalize();

        if (this.menu) {
            this.menu.destroy();
            this.menu = null;
        }
    }
}

function main(metadata, orientation, panel_height, instanceId) {
    return new RoseusIslandApplet(metadata, orientation, panel_height, instanceId);
}
