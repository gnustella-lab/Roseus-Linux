/* Roseus Linux 0.6.0: menu mobile e cópia de comandos.
   O conteúdo e a navegação funcionam sem JavaScript; os botões de copiar
   e o menu recolhido são melhoria progressiva. */
(function () {
  "use strict";

  document.documentElement.classList.add("js");

  var toggle = document.querySelector(".nav-toggle");
  var menu = document.getElementById("menu");

  function setMenu(open, returnFocus) {
    if (!toggle || !menu) return;
    toggle.setAttribute("aria-expanded", String(open));
    toggle.setAttribute("aria-label", open ? "Fechar menu" : "Abrir menu");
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

  document.querySelectorAll(".copy-btn").forEach(function (button) {
    var timer = null;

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
        button.setAttribute("aria-label", "Copiar comando");
        button.classList.remove("is-copied");
      }, 1800);
    });
  });
})();
