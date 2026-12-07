// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React from "react";

interface IconProps {
  size?: number;
  className?: string;
}

interface DLLusionWordmarkProps {
  dragRegion?: boolean;
  className?: string;
}

export const DLLusionWordmark: React.FC<DLLusionWordmarkProps> = ({
  dragRegion = false,
  className,
}) => {
  const dragProps = dragRegion ? ({ "data-tauri-drag-region": true } as const) : {};
  return (
    <span
      className={className ? `dllusion-wordmark ${className}` : "dllusion-wordmark"}
      {...dragProps}
    >
      <span className="dllusion-dll" {...dragProps}>
        DLL
      </span>
      <span className="dllusion-usion" {...dragProps}>
        usion
      </span>
    </span>
  );
};

export const FiTLogoIcon: React.FC<IconProps> = ({ size = 16, className }) => (
  // Gleiches Motiv wie crates/fit_shell/icons/icon-source.svg
  <svg width={size} height={size} viewBox="64 64 896 896" fill="none" className={className} aria-hidden="true">
    <rect x="64" y="64" width="896" height="896" rx="200" fill="#0D0F0E" />
    <rect x="66" y="66" width="892" height="892" rx="198" stroke="#FFFFFF" strokeOpacity="0.07" strokeWidth="4" />
    <g fill="#F5F5F4">
      <rect x="120" y="190" width="124" height="660" rx="16" />
      <rect x="120" y="190" width="284" height="124" rx="16" />
      <rect x="120" y="456" width="248" height="116" rx="16" />
      <rect x="432" y="570" width="124" height="280" rx="16" />
      <circle cx="494" cy="440" r="74" />
    </g>
    <rect x="626" y="190" width="284" height="124" rx="16" fill="#34D399" />
    <rect x="626" y="620" width="78" height="230" rx="14" fill="#10B981" />
    <rect x="729" y="340" width="78" height="510" rx="14" fill="#34D399" />
    <rect x="832" y="480" width="78" height="370" rx="14" fill="#10B981" />
  </svg>
);

export const LockIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <rect x="3" y="7" width="10" height="7" rx="1.5" stroke="currentColor" strokeWidth="1.4" />
    <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
);

export const UnlockIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <rect x="3" y="7" width="10" height="7" rx="1.5" stroke="currentColor" strokeWidth="1.4" />
    <path d="M5.5 7V4.5a2.5 2.5 0 0 1 4.7-1.2" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
);

export const GlobeIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <circle cx="8" cy="8" r="6.3" stroke="currentColor" strokeWidth="1.2" />
    <ellipse cx="8" cy="8" rx="2.8" ry="6.3" stroke="currentColor" strokeWidth="1.2" />
    <path d="M1.9 6h12.2M1.9 10h12.2" stroke="currentColor" strokeWidth="1.2" />
  </svg>
);

export const ShieldIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path
      d="M8 1.5L13 3.5V7.5C13 10.8 10.9 13.4 8 14.5C5.1 13.4 3 10.8 3 7.5V3.5L8 1.5Z"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinejoin="round"
    />
    <path d="M5.8 8L7.3 9.5L10.3 6.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

export const EyeOffIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M2 2L14 14" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
    <path
      d="M6.4 4.2C6.9 4.07 7.44 4 8 4C11.2 4 13.5 6.4 14.3 8C13.95 8.7 13.4 9.5 12.65 10.2M9.9 11.65C9.3 11.88 8.67 12 8 12C4.8 12 2.5 9.6 1.7 8C2.15 7.1 2.9 6.1 3.9 5.3"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
    />
  </svg>
);

export const EyeIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path
      d="M1.7 8C2.5 6.4 4.8 4 8 4C11.2 4 13.5 6.4 14.3 8C13.5 9.6 11.2 12 8 12C4.8 12 2.5 9.6 1.7 8Z"
      stroke="currentColor"
      strokeWidth="1.4"
    />
    <circle cx="8" cy="8" r="2" stroke="currentColor" strokeWidth="1.4" />
  </svg>
);

export const OverviewIcon: React.FC<IconProps> = ({ size = 16, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <rect x="2" y="2" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.4" />
    <rect x="9" y="2" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.4" />
    <rect x="2" y="9" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.4" />
    <rect x="9" y="9" width="5" height="5" rx="1" stroke="currentColor" strokeWidth="1.4" />
  </svg>
);

export const RepeatIcon: React.FC<IconProps> = ({ size = 16, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M11.5 2.5L13.5 4.5L11.5 6.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
    <path d="M3 7.5V6C3 5.17 3.67 4.5 4.5 4.5H13.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
    <path d="M4.5 13.5L2.5 11.5L4.5 9.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
    <path d="M13 8.5V10C13 10.83 12.33 11.5 11.5 11.5H2.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
);

export const ReceiptIcon: React.FC<IconProps> = ({ size = 16, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path
      d="M3.5 2H12.5V14L10.5 12.7L8 14L5.5 12.7L3.5 14V2Z"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinejoin="round"
    />
    <path d="M5.5 5.5H10.5M5.5 8.5H9" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
);

export const LandmarkIcon: React.FC<IconProps> = ({ size = 16, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M8 2L13.5 5H2.5L8 2Z" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" />
    <path d="M4 5V11.5M8 5V11.5M12 5V11.5M2.5 13.5H13.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
);

export const VaultIcon: React.FC<IconProps> = ({ size = 16, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <rect x="2.5" y="2.5" width="11" height="11" rx="1.8" stroke="currentColor" strokeWidth="1.4" />
    <circle cx="8" cy="8" r="2.2" stroke="currentColor" strokeWidth="1.4" />
    <path d="M8 5.8V4.5M8 11.5V10.2M10.2 8H11.5M4.5 8H5.8" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
);

export const DragGripIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="currentColor" className={className} aria-hidden="true">
    <circle cx="5.5" cy="3.5" r="1.15" />
    <circle cx="10.5" cy="3.5" r="1.15" />
    <circle cx="5.5" cy="8" r="1.15" />
    <circle cx="10.5" cy="8" r="1.15" />
    <circle cx="5.5" cy="12.5" r="1.15" />
    <circle cx="10.5" cy="12.5" r="1.15" />
  </svg>
);

export const ChevronLeftIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M10 3.5L5.5 8L10 12.5" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

export const ChevronRightIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M6 3.5L10.5 8L6 12.5" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

export const PlusIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M8 3V13M3 8H13" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
  </svg>
);

export const TrashIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M3 4.5H13M6 4.5V3H10V4.5M5 4.5V12.5C5 13.05 5.45 13.5 6 13.5H10C10.55 13.5 11 13.05 11 12.5V4.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

export const CheckIcon: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M3.5 8.5L6.5 11.5L12.5 4.5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

export const CopyIcon: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <rect x="5.5" y="5.5" width="8" height="8" rx="1.2" stroke="currentColor" strokeWidth="1.4" />
    <path d="M3.5 10.5H3C2.45 10.5 2 10.05 2 9.5V3C2 2.45 2.45 2 3 2H9.5C10.05 2 10.5 2.45 10.5 3V3.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
);

export const AlertTriangleIcon: React.FC<IconProps> = ({ size = 15, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M8 2.2L14.2 13.2H1.8L8 2.2Z" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" />
    <path d="M8 6.5V9.5M8 11.4V11.6" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
  </svg>
);

export const InfoIcon: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <circle cx="8" cy="8" r="6" stroke="currentColor" strokeWidth="1.4" />
    <path d="M8 7.2V11.2M8 4.8V5.1" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
  </svg>
);

export const CalendarIcon: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <rect x="2.2" y="3.2" width="11.6" height="10.6" rx="1.5" stroke="currentColor" strokeWidth="1.3" />
    <path d="M5.2 1.8V4.2M10.8 1.8V4.2M2.4 6.5H13.6" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
  </svg>
);

export const MinimizeIcon: React.FC<IconProps> = ({ size = 10, className }) => (
  <svg width={size} height={size} viewBox="0 0 10 10" fill="none" className={className} aria-hidden="true">
    <path d="M1 5H9" stroke="currentColor" strokeWidth="1.1" />
  </svg>
);

export const MaximizeIcon: React.FC<IconProps> = ({ size = 10, className }) => (
  <svg width={size} height={size} viewBox="0 0 10 10" fill="none" className={className} aria-hidden="true">
    <rect x="1.5" y="1.5" width="7" height="7" stroke="currentColor" strokeWidth="1.1" />
  </svg>
);

export const RestoreIcon: React.FC<IconProps> = ({ size = 10, className }) => (
  <svg width={size} height={size} viewBox="0 0 10 10" fill="none" className={className} aria-hidden="true">
    <rect x="1.5" y="3" width="5.5" height="5.5" stroke="currentColor" strokeWidth="1.1" />
    <path d="M3 3V1.5H8.5V7H7" stroke="currentColor" strokeWidth="1.1" />
  </svg>
);

export const CloseIcon: React.FC<IconProps> = ({ size = 10, className }) => (
  <svg width={size} height={size} viewBox="0 0 10 10" fill="none" className={className} aria-hidden="true">
    <path d="M1.5 1.5L8.5 8.5M8.5 1.5L1.5 8.5" stroke="currentColor" strokeWidth="1.1" strokeLinecap="round" />
  </svg>
);

export const MenuIcon: React.FC<IconProps> = ({ size = 15, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M2.5 4H13.5M2.5 8H13.5M2.5 12H13.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
  </svg>
);

export const ChevronDownIcon: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M4 6L8 10L12 6" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);

export const SparkleCheckIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <circle cx="7.5" cy="8.5" r="5.5" stroke="currentColor" strokeWidth="1.35" />
    <path d="M5.2 8.6L6.8 10.2L10 6.8" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
    <path d="M13.2 2.2V4.6M12 3.4H14.4" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
  </svg>
);

export const EditIcon: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M11.3 2.5 13.5 4.7 5.2 13H3v-2.2l8.3-8.3Z" stroke="currentColor" strokeWidth="1.35" strokeLinejoin="round" />
  </svg>
);

export const RenameIcon: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M2 5.5h7.5M2 10.5h5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
    <path d="M12 3v10M10.5 3h3M10.5 13h3" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
  </svg>
);

export const PaletteIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path
      d="M8 1.8a6.2 6.2 0 1 0 0 12.4h.9a1.5 1.5 0 0 0 1.2-2.4 1.3 1.3 0 0 1 1-2.1h1.5A1.6 1.6 0 0 0 14.2 8 6.2 6.2 0 0 0 8 1.8Z"
      stroke="currentColor"
      strokeWidth="1.35"
      strokeLinejoin="round"
    />
    <circle cx="5.2" cy="6.2" r="0.9" fill="currentColor" />
    <circle cx="8" cy="4.8" r="0.9" fill="currentColor" />
    <circle cx="10.8" cy="6.4" r="0.9" fill="currentColor" />
    <circle cx="5.5" cy="9.4" r="0.9" fill="currentColor" />
  </svg>
);

export const TagIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M2 2.5h5.3l6.5 6.5-4.8 4.8L2.5 7.3V2.5Z" stroke="currentColor" strokeWidth="1.35" strokeLinejoin="round" />
    <circle cx="5.2" cy="5.6" r="1.1" fill="currentColor" />
  </svg>
);

export const UndoIcon: React.FC<IconProps> = ({ size = 12, className }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={className} aria-hidden="true">
    <path d="M4.5 6.5H10a3.5 3.5 0 0 1 0 7H6" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
    <path d="M6.5 4 4 6.5 6.5 9" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
  </svg>
);