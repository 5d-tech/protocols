// Inline scripts for the page head, for two things Vocs has no option for.
//
// Each script is plain browser JavaScript in a string: Vocs writes it into
// the head as it is, after its own theme script, and it runs before the page
// is drawn. Both read names that Vocs does not document (the `vocs-theme`
// storage key, the `data-v-logo` attribute), so check them when you upgrade
// Vocs: open a built page with empty site storage, see that it is dark, and
// click the logo.

/**
 * Makes dark the theme of a reader who has not chosen one. Vocs follows the
 * operating system when its storage key is empty. This script stores `dark`
 * there first, so the reader gets dark and the theme switch still works: a
 * choice the reader makes is stored in the same key and is not replaced.
 */
export const darkByDefault = `(function () {
  try {
    if (localStorage.getItem("vocs-theme")) return;
    localStorage.setItem("vocs-theme", "dark");
    var root = document.documentElement;
    root.setAttribute("data-vocs-theme", "dark");
    root.style.colorScheme = "dark";
  } catch (error) {}
})();`;

/**
 * Makes the logo open the root of the origin (the developer site that the
 * docs are a part of), not the docs' first page. Vocs links its logo to the
 * docs' first page and navigates in the page. The script sets the link's
 * address when the pointer or the focus reaches it, and on a plain click it
 * stops Vocs and loads the root.
 */
export const logoOpensSiteRoot = `(function () {
  function logoLink(event) {
    var target = event.target;
    if (!(target instanceof Element)) return null;
    var link = target.closest("a");
    return link && link.querySelector("[data-v-logo]") ? link : null;
  }
  function point(event) {
    var link = logoLink(event);
    if (link) link.setAttribute("href", "/");
  }
  document.addEventListener("pointerover", point, true);
  document.addEventListener("focusin", point, true);
  document.addEventListener(
    "click",
    function (event) {
      var link = logoLink(event);
      if (!link) return;
      link.setAttribute("href", "/");
      if (event.button !== 0) return;
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      event.stopPropagation();
      window.location.assign("/");
    },
    true,
  );
})();`;
