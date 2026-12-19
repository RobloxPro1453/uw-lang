// "Show developer details" switch (TASARIM_SISTEMI §4 rule 5).
// Kit file lines, lock predictions, raw source previews and internal counters
// are useful while building Studio itself but noise for a modder, so they stay
// hidden unless this switch is on. Elements with the class `uw-dev` are hidden
// by CSS; components that need a branch use the hook.
import { useEffect, useState } from "react";

const KEY = "uw-dev-details";
const EVENT = "uw-dev-details-change";

export function devDetailsOn(): boolean {
  try {
    return localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

function apply(on: boolean) {
  document.documentElement.dataset.dev = on ? "1" : "0";
}

export function setDevDetails(on: boolean) {
  try {
    localStorage.setItem(KEY, on ? "1" : "0");
  } catch {
    /* storage unavailable: the switch only lasts this session */
  }
  apply(on);
  window.dispatchEvent(new Event(EVENT));
}

apply(devDetailsOn());

export function useDevDetails(): boolean {
  const [on, setOn] = useState(devDetailsOn);
  useEffect(() => {
    const h = () => setOn(devDetailsOn());
    window.addEventListener(EVENT, h);
    return () => window.removeEventListener(EVENT, h);
  }, []);
  return on;
}
