import type { ReactNode } from "react";

function Icon({ children, size = 24 }: { children: ReactNode; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      {children}
    </svg>
  );
}

export function SendIcon() {
  return (
    <Icon>
      <rect x="10.25" y="11" width="3.5" height="9.5" rx="1" />
      <g transform="rotate(45 12 4)">
        <rect x="12" y="4" width="3.5" height="10.5" rx="1" />
        <rect x="16.5" y="4" width="6" height="3.5" rx="1" />
      </g>
    </Icon>
  );
}

export function CloseIcon() {
  return (
    <Icon>
      <g transform="rotate(45 12 12)">
        <rect x="10.5" y="3.5" width="3" height="17" rx="1" />
        <rect x="3.5" y="10.5" width="6.4" height="3" rx="1" />
        <rect x="14.1" y="10.5" width="6.4" height="3" rx="1" />
      </g>
    </Icon>
  );
}

export function DoneIcon({ size = 16 }: { size?: number }) {
  return (
    <Icon size={size}>
      <g transform="rotate(45 12 12)">
        <rect x="13" y="1.5" width="4.5" height="17" rx="1" />
        <rect x="6" y="14" width="5.5" height="4.5" rx="1" />
      </g>
    </Icon>
  );
}

export function TodayIcon() {
  return (
    <Icon>
      <rect x="6" y="3" width="12" height="3" rx="1" />
      <rect x="3" y="8.5" width="18" height="7" rx="1.5" />
      <rect x="6" y="18" width="12" height="3" rx="1" />
    </Icon>
  );
}

export function ScheduleIcon() {
  return (
    <Icon>
      <rect x="3" y="4" width="9" height="4.5" rx="1" />
      <rect x="8" y="10" width="13" height="4.5" rx="1" />
      <rect x="4.5" y="16" width="8" height="4.5" rx="1" />
    </Icon>
  );
}

export function TasksIcon() {
  return (
    <Icon>
      <rect x="3" y="4" width="4.5" height="4.5" rx="1" />
      <rect x="10" y="4" width="11" height="4.5" rx="1" />
      <rect x="3" y="10" width="4.5" height="4.5" rx="1" />
      <rect x="10" y="10" width="11" height="4.5" rx="1" />
      <rect x="3" y="16" width="4.5" height="4.5" rx="1" />
      <rect x="10" y="16" width="7" height="4.5" rx="1" />
    </Icon>
  );
}

export function SettingsIcon() {
  return (
    <Icon>
      <rect x="3" y="6" width="9" height="3" rx="1" />
      <rect x="13.5" y="3.5" width="4" height="8" rx="1" />
      <rect x="19" y="6" width="2" height="3" rx="1" />
      <rect x="3" y="15" width="2" height="3" rx="1" />
      <rect x="6.5" y="12.5" width="4" height="8" rx="1" />
      <rect x="12" y="15" width="9" height="3" rx="1" />
    </Icon>
  );
}

export function BackIcon() {
  return (
    <Icon>
      <g transform="rotate(-45 8 12)">
        <rect x="8" y="12" width="9.5" height="3" rx="1" />
        <rect x="8" y="15.6" width="3" height="5.9" rx="1" />
      </g>
    </Icon>
  );
}

export function LateIcon() {
  return (
    <Icon size={14}>
      <rect x="9.5" y="2" width="5" height="12.5" rx="1" />
      <rect x="9.5" y="17" width="5" height="5" rx="1" />
    </Icon>
  );
}

export function MicIcon() {
  return (
    <Icon>
      <rect x="9" y="2" width="6" height="11.5" rx="2" />
      <rect x="4.5" y="10" width="2.75" height="7.5" rx="1" />
      <rect x="16.75" y="10" width="2.75" height="7.5" rx="1" />
      <rect x="4.5" y="15.25" width="15" height="2.75" rx="1" />
      <rect x="10.6" y="18" width="2.8" height="4" rx="1" />
    </Icon>
  );
}

export function WaveIcon() {
  return (
    <Icon>
      <rect x="3" y="9" width="3" height="6" rx="1" />
      <rect x="8" y="4" width="3" height="16" rx="1" />
      <rect x="13" y="7" width="3" height="10" rx="1" />
      <rect x="18" y="9.5" width="3" height="5" rx="1" />
    </Icon>
  );
}

export function StartIcon() {
  return (
    <Icon size={22}>
      <rect x="6" y="3" width="3.75" height="18" rx="1" />
      <rect x="10.75" y="6" width="3.75" height="12" rx="1" />
      <rect x="15.5" y="9" width="3.75" height="6" rx="1" />
    </Icon>
  );
}

export function SnoozeIcon() {
  return (
    <Icon size={22}>
      <rect x="3" y="3" width="18" height="2.75" rx="1" />
      <rect x="3" y="18.25" width="18" height="2.75" rx="1" />
      <rect x="3" y="3" width="2.75" height="18" rx="1" />
      <rect x="18.25" y="3" width="2.75" height="18" rx="1" />
      <rect x="10.25" y="7.75" width="2.75" height="6.5" rx="1" />
      <rect x="10.25" y="11.5" width="5.75" height="2.75" rx="1" />
    </Icon>
  );
}

export function ChevronIcon({ down = false }: { down?: boolean }) {
  return (
    <Icon size={18}>
      <g transform={down ? "rotate(225 12 12)" : "rotate(45 12 12)"}>
        <rect x="8" y="8" width="12" height="3.5" rx="1" />
        <rect x="8" y="12.2" width="3.5" height="7.8" rx="1" />
      </g>
    </Icon>
  );
}
