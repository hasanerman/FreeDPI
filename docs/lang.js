(function () {
  var KEY = "freedpi-site-lang";
  var root = document.documentElement;
  var SUPPORTED = (root.getAttribute("data-langs") || "en").split(",");
  var page = root.getAttribute("data-page-lang") || "en";

  function stored() {
    try {
      return localStorage.getItem(KEY);
    } catch (error) {
      return null;
    }
  }

  function remember(lang) {
    try {
      localStorage.setItem(KEY, lang);
    } catch (error) {
      return;
    }
  }

  function preferred() {
    var list = navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || "en"];
    for (var i = 0; i < list.length; i++) {
      var code = String(list[i]).toLowerCase().slice(0, 2);
      if (SUPPORTED.indexOf(code) !== -1) return code;
    }
    return "en";
  }

  var choice = stored();
  var wanted = preferred();
  if (!choice && page === "en" && wanted !== "en" && !/bot|crawl|spider/i.test(navigator.userAgent)) {
    location.replace(wanted + "/" + location.search + location.hash);
    return;
  }

  document.addEventListener("click", function (event) {
    var link = event.target.closest && event.target.closest("[data-lang]");
    if (link) remember(link.getAttribute("data-lang"));
  });
})();
