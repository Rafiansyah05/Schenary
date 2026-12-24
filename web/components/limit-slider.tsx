import { duration } from "@/lib/time";
import { Slider } from "./slider";

type Props = { minutes: number; onChange: (minutes: number) => void };

export function LimitSlider({ minutes, onChange }: Props) {
  return (
    <div>
      <output className="tabular block text-[28px] font-semibold tracking-[-0.02em]">{duration(minutes)}</output>
      <Slider
        label="Batas tugas per hari"
        value={minutes}
        shown={duration(minutes)}
        min={60}
        max={600}
        step={30}
        ends={["1 jam", "10 jam"]}
        onChange={onChange}
      />
    </div>
  );
}
