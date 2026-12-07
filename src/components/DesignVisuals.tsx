// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

import React, { useEffect, useState } from "react";
import { useI18n } from "../i18n";
import { DesignId } from "../theme/themes";
import { FiTLogoIcon } from "./Icons";

/** Skalenring des Tresors, 400 x 400. */
const DialRing: React.FC<{ children: React.ReactNode; className?: string }> = ({
  children,
  className,
}) => (
  <svg viewBox="0 0 400 400" className={className} aria-hidden="true">
    <defs>
      <radialGradient id="fit-dial" cx=".4" cy=".3">
        <stop offset="0" stopColor="#6b6960" />
        <stop offset="1" stopColor="#2a2926" />
      </radialGradient>
    </defs>
    <circle cx="200" cy="200" r="198" fill="#1a1917" />
    <circle cx="200" cy="200" r="190" fill="url(#fit-dial)" stroke="#86847a" strokeWidth="2" />
    {Array.from({ length: 60 }, (_, i) => (
      <line
        key={i}
        x1="200"
        y1="20"
        x2="200"
        y2={i % 5 ? 28 : 36}
        stroke="var(--accent)"
        strokeWidth={i % 5 ? 1.5 : 3.5}
        transform={`rotate(${i * 6} 200 200)`}
      />
    ))}
    <circle cx="200" cy="200" r="132" fill="#232220" stroke="#8f6a22" strokeWidth="3" />
    {children}
  </svg>
);

const LockClock: React.FC = () => {
  const { locale } = useI18n();
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 5000);
    return () => window.clearInterval(id);
  }, []);
  const format = (options: Intl.DateTimeFormatOptions) => {
    try {
      return new Intl.DateTimeFormat(locale, options).format(now);
    } catch {
      return new Intl.DateTimeFormat("en", options).format(now);
    }
  };
  return (
    <div className="lock-clock">
      <span className="lock-clock-time">{format({ hour: "2-digit", minute: "2-digit" })}</span>
      <span>{format({ weekday: "long", day: "numeric", month: "long" })}</span>
    </div>
  );
};

/** Bild über der Überschrift des Sperrfensters. */
export const LockVisual: React.FC<{ design: DesignId }> = ({ design }) => {
  if (design === "vault") {
    return (
      <DialRing className="lock-dial">
        <g stroke="var(--accent)" strokeWidth="20" strokeLinecap="round">
          <path d="M200 105V295M118 153L282 247M282 153L118 247" />
        </g>
        <circle cx="200" cy="200" r="42" fill="var(--accent)" />
        <circle cx="200" cy="200" r="28" fill="#8f6a22" />
      </DialRing>
    );
  }
  if (design === "flow") {
    return (
      <svg viewBox="0 0 460 190" className="lock-streams" aria-hidden="true">
        <g fill="none" strokeWidth="14" opacity=".85">
          <path d="M0 10C200 10 180 100 230 130" stroke="#53b4f0" />
          <path d="M0 70C160 70 170 120 230 130" stroke="#e8a94f" />
          <path d="M460 20C290 20 280 100 230 130" stroke="#fb7185" />
          <path d="M460 85C310 85 290 120 230 130" stroke="#6ee7ff" />
        </g>
        <circle cx="230" cy="132" r="50" fill="var(--bg-canvas)" stroke="var(--text-primary)" strokeWidth="3" />
        <g fill="var(--text-primary)">
          <circle cx="230" cy="122" r="14" />
          <path d="M223 130h14l6 30h-26z" />
        </g>
      </svg>
    );
  }
  return (
    <>
      {design === "glass" && <LockClock />}
      <FiTLogoIcon size={design === "console" ? 72 : 56} className="lock-logo" />
    </>
  );
};

export interface FlowPart {
  label: string;
  cents: number;
  text: string;
  color: string;
}

interface BudgetVisualProps {
  design: DesignId;
  paidCents: number;
  openCents: number;
  freeCents: number;
  label: string;
  value: string;
  negative: boolean;
  sources: FlowPart[];
  targets: FlowPart[];
}

/** Ring, Tresorskala oder Geldfluss über den Kennzahlen; andere Designs haben keins. */
export const BudgetVisual: React.FC<BudgetVisualProps> = ({
  design,
  paidCents,
  openCents,
  freeCents,
  label,
  value,
  negative,
  sources,
  targets,
}) => {
  const total = Math.max(1, paidCents + openCents + freeCents);
  const paid = (paidCents / total) * 100;
  const open = (openCents / total) * 100;

  if (design === "glass" || design === "vault") {
    const radius = design === "glass" ? 182 : 160;
    const arcs = (
      <g fill="none" strokeWidth={design === "glass" ? 28 : 14} transform="rotate(-90 200 200)">
        {design === "glass" && <circle cx="200" cy="200" r={radius} stroke="rgba(255,255,255,.16)" />}
        <circle cx="200" cy="200" r={radius} stroke="var(--accent)" pathLength={100} strokeDasharray={`${paid} 100`} />
        <circle cx="200" cy="200" r={radius} stroke="var(--accent-amber)" pathLength={100} strokeDasharray={`${open} 100`} strokeDashoffset={-paid} />
      </g>
    );
    return (
      <div className={`budget-ring ${negative ? "is-negative" : ""}`}>
        {design === "vault" ? (
          <DialRing>{arcs}</DialRing>
        ) : (
          <svg viewBox="0 0 400 400" aria-hidden="true">
            {arcs}
          </svg>
        )}
        <div className="budget-ring-text">
          <span>{label}</span>
          <strong className="tabular-nums selectable-text">{value}</strong>
        </div>
      </div>
    );
  }

  if (design === "flow") {
    const from = sources.filter((p) => p.cents > 0);
    const to = targets.filter((p) => p.cents > 0);
    const sum = (parts: FlowPart[]) => parts.reduce((s, p) => s + p.cents, 0);
    // Bei Überziehung fließt mehr ab als zu; die größere Seite gibt den Maßstab vor.
    const scale = 150 / Math.max(1, sum(from), sum(to));
    const gap = 56 / Math.max(1, to.length);
    let sourceY = 28;
    let targetY = gap / 2;
    let streamY = 28;
    return (
      <svg viewBox="0 0 1200 210" className="budget-flow" aria-hidden="true">
        {to.map((part) => {
          const h = part.cents * scale;
          const a = streamY;
          const b = targetY;
          streamY += h;
          targetY += h + gap;
          return (
            <g key={part.label}>
              <path
                d={`M198 ${a}C540 ${a} 560 ${b} 900 ${b}V${b + h}C560 ${b + h} 540 ${a + h} 198 ${a + h}Z`}
                fill={part.color}
                opacity=".7"
              />
              <rect x="900" y={b} width="8" height={Math.max(1, h)} fill={part.color} />
              <text x="922" y={b + h / 2 + 5}>
                {part.label}
                <tspan dx="10">{part.text}</tspan>
              </text>
            </g>
          );
        })}
        {from.map((part) => {
          const h = part.cents * scale;
          const y = sourceY;
          sourceY += h;
          return (
            <g key={part.label}>
              <rect x="190" y={y} width="8" height={Math.max(1, h - 1)} fill={part.color} />
              <text x="178" y={Math.max(y + h / 2, y + 2)} textAnchor="end">
                {part.label}
                <tspan x="178" dy="17">
                  {part.text}
                </tspan>
              </text>
            </g>
          );
        })}
      </svg>
    );
  }
  return null;
};
