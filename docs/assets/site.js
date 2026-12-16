/* Roseus Linux 0.7.1: tema claro/escuro, menu mobile, cópia de comandos e
   abertura de detalhes por âncora. O conteúdo e a navegação funcionam sem
   JavaScript; o tema padrão é o escuro definido no HTML. */
(function () {
  "use strict";

  var root = document.documentElement;
  root.classList.add("js");

  var STORAGE_KEY = "roseus-site-theme";
  var themeButton = document.querySelector(".theme-toggle");

  function currentTheme() {
    return root.classList.contains("theme-light") ? "light" : "dark";
  }

  function applyTheme(theme, persist) {
    var next = theme === "light" ? "light" : "dark";
    root.classList.remove("theme-light", "theme-dark");
    root.classList.add("theme-" + next);

    if (themeButton) {
      var label = next === "light" ? "Ativar tema escuro" : "Ativar tema claro";
      themeButton.setAttribute("aria-label", label);
      themeButton.setAttribute("title", label);
    }

    if (persist) {
      try {
        localStorage.setItem(STORAGE_KEY, next);
      } catch (error) {}
    }
  }

  if (themeButton) {
    applyTheme(currentTheme(), false);
    themeButton.addEventListener("click", function () {
      applyTheme(currentTheme() === "dark" ? "light" : "dark", true);
    });
  }

  var toggle = document.querySelector(".nav-toggle");
  var menu = document.getElementById("menu");

  function setMenu(open, returnFocus) {
    if (!toggle || !menu) return;
    toggle.setAttribute("aria-expanded", String(open));
    toggle.setAttribute("aria-label", open ? "Fechar menu" : "Abrir menu");
    toggle.classList.toggle("is-open", open);
    menu.classList.toggle("is-open", open);
    if (!open && returnFocus) toggle.focus();
  }

  if (toggle && menu) {
    toggle.addEventListener("click", function () {
      setMenu(toggle.getAttribute("aria-expanded") !== "true", false);
    });

    menu.addEventListener("click", function (event) {
      if (event.target.closest("a")) setMenu(false, false);
    });

    document.addEventListener("click", function (event) {
      if (toggle.getAttribute("aria-expanded") !== "true") return;
      if (!menu.contains(event.target) && !toggle.contains(event.target)) {
        setMenu(false, false);
      }
    });

    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape" && toggle.getAttribute("aria-expanded") === "true") {
        setMenu(false, true);
      }
    });
  }

  function openHashDetails() {
    var id = "";
    try {
      id = decodeURIComponent(window.location.hash.slice(1));
    } catch (error) {
      id = window.location.hash.slice(1);
    }
    if (!id) return;
    var target = document.getElementById(id);
    if (!target) return;
    if (target.tagName === "DETAILS") {
      target.open = true;
      return;
    }
    var parent = target.closest("details");
    if (parent) parent.open = true;
  }

  window.addEventListener("hashchange", openHashDetails);
  openHashDetails();

  document.querySelectorAll(".copy-btn").forEach(function (button) {
    var timer = null;
    var originalLabel = button.getAttribute("aria-label") || "Copiar comando";

    button.addEventListener("click", async function () {
      var block = button.closest(".code-block");
      var code = block ? block.querySelector("code") : null;
      if (!code) return;

      var copied = false;
      try {
        if (navigator.clipboard && window.isSecureContext) {
          await navigator.clipboard.writeText(code.textContent);
          copied = true;
        } else {
          var area = document.createElement("textarea");
          area.value = code.textContent;
          area.setAttribute("readonly", "");
          area.style.position = "fixed";
          area.style.top = "-1000px";
          area.style.opacity = "0";
          document.body.appendChild(area);
          area.select();
          copied = document.execCommand("copy");
          area.remove();
          button.focus();
        }
      } catch (error) {
        copied = false;
      }

      window.clearTimeout(timer);
      button.textContent = copied ? "Copiado" : "Falhou";
      button.setAttribute("aria-label", copied ? "Comando copiado" : "Falha ao copiar comando");
      button.classList.toggle("is-copied", copied);

      timer = window.setTimeout(function () {
        button.textContent = "Copiar";
        button.setAttribute("aria-label", originalLabel);
        button.classList.remove("is-copied");
      }, 1800);
    });
  });
})();
