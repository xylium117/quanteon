import { useEffect, useRef, useState } from "react";
import type { SimulationStatus } from "@quanteon/core";

/**
 * Smooth 60fps interpolated simulation progress shared between the Top Bar
 * and Simulation Studio so all Simulate buttons and the top progress bar
 * always display the exact same value without 10%->20% jumps.
 */
export function useSmoothProgress(status: SimulationStatus) {
  const [displayProgress, setDisplayProgress] = useState(0);
  const [visible, setVisible] = useState(false);
  const targetRef = useRef(0);

  useEffect(() => {
    if (status.state === "running") {
      setVisible(true);
      targetRef.current = Math.max(status.progress, 2);
    } else if (status.state === "completed") {
      targetRef.current = 100;
      const t = window.setTimeout(() => {
        setVisible(false);
        setDisplayProgress(0);
        targetRef.current = 0;
      }, 650);
      return () => window.clearTimeout(t);
    } else {
      setVisible(false);
      setDisplayProgress(0);
      targetRef.current = 0;
    }
  }, [status.state, status.progress]);

  useEffect(() => {
    if (!visible) return;
    let rafId = 0;
    const tick = () => {
      setDisplayProgress((prev) => {
        if (status.state === "running" && targetRef.current < 96) {
          targetRef.current = Math.min(96, targetRef.current + 0.16);
        }
        const target = targetRef.current;
        const diff = target - prev;
        if (Math.abs(diff) < 0.08) return target;
        return prev + diff * 0.16;
      });
      rafId = window.requestAnimationFrame(tick);
    };
    rafId = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(rafId);
  }, [visible, status.state]);

  return {
    displayProgress,
    roundedProgress: Math.min(100, Math.max(0, Math.round(displayProgress))),
    visible,
  };
}
