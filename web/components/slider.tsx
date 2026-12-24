import type { CSSProperties } from "react";

type Props = {
  label: string;
  value: number;
  shown: string;
  min: number;
  max: number;
  step: number;
  ends: [string, string];
  onChange: (value: number) => void;
};

export function Slider({ label, value, shown, min, max, step, ends, onChange }: Props) {
  const filled = { "--filled": `${((value - min) / (max - min)) * 100}%` } as CSSProperties;

  return (
    <>
      <input
        type="range"
        className="slider"
        style={filled}
        aria-label={label}
        aria-valuetext={shown}
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      <div aria-hidden="true" className="flex justify-between text-[13px] text-ink-2">
        <span>{ends[0]}</span>
        <span>{ends[1]}</span>
      </div>
    </>
  );
}
