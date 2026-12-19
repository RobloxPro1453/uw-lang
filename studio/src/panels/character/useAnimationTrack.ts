// Animation track state for one character skeleton (S27): selectable
// animation, raw key loading (existing S26 command through the bounded
// cache), play/pause, loop, speed, frame slider/step. Frame units are the
// BRF key frame indices sampled at 30 fps (the same convention as the S26
// viewer timeline).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { BrfAnimationOut, AnimationRange } from "../model3d/viewerMath";
import { animationFrameRange } from "./characterMath";
import {
  errorText,
  loadAnimationCached,
  type PreviewAnimationInfo,
} from "./characterData";

export interface AnimationTrack {
  selectedKey: string | null;
  selectedInfo: PreviewAnimationInfo | null;
  data: BrfAnimationOut | null;
  loading: boolean;
  error: string | null;
  frame: number;
  range: AnimationRange | null;
  playing: boolean;
  loop: boolean;
  speed: number;
  select: (key: string | null) => void;
  selectRest: () => void;
  setFrame: (frame: number) => void;
  step: (delta: number) => void;
  setPlaying: (playing: boolean) => void;
  setLoop: (loop: boolean) => void;
  setSpeed: (speed: number) => void;
}

export function animationKeyOf(info: PreviewAnimationInfo): string {
  return `${info.path}::${info.name}`;
}

export function useAnimationTrack(
  animations: PreviewAnimationInfo[],
  defaultKey: string | null,
): AnimationTrack {
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [data, setData] = useState<BrfAnimationOut | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [frame, setFrameState] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [loop, setLoop] = useState(true);
  const [speed, setSpeed] = useState(1);
  const frameRef = useRef(0);
  const explicitRestRef = useRef(false);
  const listSig = animations.map((a) => animationKeyOf(a)).join("|");

  const selectedInfo = useMemo(
    () => animations.find((a) => animationKeyOf(a) === selectedKey) ?? null,
    [animations, selectedKey],
  );

  // When the available animation list changes (new skeleton / rescan) drop a
  // stale selection and fall back to the caller's default unless the user
  // explicitly chose the rest pose.
  useEffect(() => {
    explicitRestRef.current = false;
    setSelectedKey((prev) => {
      if (prev && animations.some((a) => animationKeyOf(a) === prev)) return prev;
      return defaultKey;
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [listSig, defaultKey]);

  // Load the selected animation's raw keys once per path+name.
  useEffect(() => {
    if (!selectedKey || !selectedInfo) {
      setData(null);
      setError(null);
      setLoading(false);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    setPlaying(false);
    loadAnimationCached(selectedInfo.path, selectedInfo.name)
      .then((anim) => {
        if (cancelled) return;
        setData(anim);
        const range = animationFrameRange(anim);
        frameRef.current = range.minFrame;
        setFrameState(range.minFrame);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        setData(null);
        setError(errorText(e));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedKey, selectedInfo]);

  const range = useMemo<AnimationRange | null>(
    () => (data ? animationFrameRange(data) : null),
    [data],
  );

  const setFrame = useCallback(
    (next: number) => {
      let v = Number.isFinite(next) ? next : 0;
      if (range) {
        v = Math.min(range.maxFrame, Math.max(range.minFrame, v));
      }
      frameRef.current = v;
      setFrameState(v);
    },
    [range],
  );

  // Playback loop (~30 fps key-frame units, capped React updates).
  useEffect(() => {
    if (!playing || !data || !range || !range.hasKeys) return;
    const span = range.maxFrame - range.minFrame;
    if (span <= 0) {
      setPlaying(false);
      return;
    }
    let raf = 0;
    let last = performance.now();
    let acc = 0;
    const tick = (now: number) => {
      const dt = Math.min(0.1, Math.max(0, (now - last) / 1000));
      last = now;
      acc += dt;
      if (acc >= 1 / 30) {
        const advance = acc * 30 * speed;
        acc = 0;
        let next = frameRef.current + advance;
        if (next >= range.maxFrame) {
          if (loop) {
            next = range.minFrame + ((next - range.minFrame) % span);
          } else {
            frameRef.current = range.maxFrame;
            setFrameState(range.maxFrame);
            setPlaying(false);
            return;
          }
        }
        frameRef.current = next;
        setFrameState(next);
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playing, data, range, loop, speed]);

  const select = useCallback((key: string | null) => {
    explicitRestRef.current = key === null;
    setSelectedKey(key);
  }, []);
  const selectRest = useCallback(() => {
    explicitRestRef.current = true;
    setSelectedKey(null);
    setPlaying(false);
  }, []);
  const step = useCallback(
    (delta: number) => {
      setPlaying(false);
      setFrame(frameRef.current + delta);
    },
    [setFrame],
  );

  return {
    selectedKey,
    selectedInfo,
    data,
    loading,
    error,
    frame,
    range,
    playing,
    loop,
    speed,
    select,
    selectRest,
    setFrame,
    step,
    setPlaying,
    setLoop,
    setSpeed,
  };
}
