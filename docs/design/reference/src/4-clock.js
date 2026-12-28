  var DAY = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"],
    MON = [
      "january",
      "february",
      "march",
      "april",
      "may",
      "june",
      "july",
      "august",
      "september",
      "october",
      "november",
      "december",
    ];
  function clock(e, mode) {
    function f() {
      var d = new Date(),
        t = ("0" + d.getHours()).slice(-2) + ":" + ("0" + d.getMinutes()).slice(-2);
      if (mode === "dots") digits(e, t, { pitch: 9 });
      else
        e.textContent =
          mode === "long"
            ? DAY[d.getDay()] + "\n" + d.getDate() + " " + MON[d.getMonth()]
            : mode === "short"
              ? DAY[d.getDay()].slice(0, 3) + " " + d.getDate() + " " + MON[d.getMonth()].slice(0, 3)
              : t;
    }
    f();
    setInterval(f, 1000);
  }

  var ICO = {
    bell: "M4 11V7L6 3.5H10L12 7V11M2.5 11.5H13.5M6.5 14H9.5",
    wired: "M5.5 2H10.5V6H5.5ZM8 6V8.5M3.5 11V8.5H12.5V11M1.8 11H5.2V14H1.8ZM10.8 11H14.2V14H10.8Z",
    bluetooth: "M4.5 5L11 11L8 14V2L11 5L4.5 11",
    cloud: "M4.5 12.5H12.5L14 11V9L12.5 7.5H11.5V6L9.5 4H7L5 6V7.5H3.5L2 9V11L3.5 12.5Z",
    note: "M6 12V3H13V10.5M3 10.5H6V13.5H3ZM10 9H13V12H10Z",
    speaker: "M2 6H5L8 3V13L5 10H2ZM10.5 5.5V10.5M13 3.5V12.5",
    cup: "M3 4H11V10L9.5 12H4.5L3 10ZM11 5.5H13.5V8.5H11M3 14.5H12",
    mic: "M6 2H10V8H6ZM3.5 7V10L5 11.5H11L12.5 10V7M8 11.5V14M5.5 14H10.5",
    contrast: "M8 2L12.5 3.5L14 8L12.5 12.5L8 14L3.5 12.5L2 8L3.5 3.5ZM8 2V14M8 5H11.5M8 8H13M8 11H11.5",
    moon: "M6.5 2L3.5 4.5L2.5 8.5L4.5 12L8.5 13.5L12.5 12L13.5 10.5L9.5 10L7 7.5L6.5 4Z",
    quiet: "M4 11V7L6 3.5H10L12 7V11M2.5 11.5H13.5M2.5 2L13.5 14",
    next: "M6 3L11 8L6 13",
    prev: "M10 3L5 8L10 13",
    down: "M3 6L8 11L13 6",
    scissors:
      "M4.6 1.8L10.7 11M11.4 1.8L5.3 11M2.4 12.5L3.7 11H5.4L6.6 12.5L5.4 14.2H3.7ZM9.4 12.5L10.6 11H12.3L13.6 12.5L12.3 14.2H10.6Z",
    camera: "M1.8 4.2H10V11.8H1.8ZM10 7L14.2 4.2V11.8L10 9",
    pin: "M6 2H10L9.5 7L12 9.5H4L6.5 7ZM8 9.5V14",
  };
  function icon(n) {
    return (
      '<svg class="hs-ico" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="' +
      ICO[n] +
      '"/></svg>'
    );
  }
