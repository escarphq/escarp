// SPDX-License-Identifier: AGPL-3.0-only

import type { Attachment } from 'svelte/attachments';

export type TooltipPlacement = 'top' | 'right' | 'bottom' | 'left';

export interface TooltipContent {
	label: string;
	shortcut?: string;
	detail?: string;
}

const SHOW_DELAY = 450;
const WARM_DELAY = 60;
const WARM_WINDOW = 600;
const GAP = 6;
const VIEWPORT_MARGIN = 4;

let tip: HTMLDivElement | undefined;
let lastHiddenAt = 0;

function ensureTip(host: Element): HTMLDivElement {
	const root = host.closest('.studio') ?? document.body;
	if (!tip) {
		tip = document.createElement('div');
		tip.className = 'studio-tooltip';
		tip.setAttribute('role', 'presentation');
		tip.setAttribute('aria-hidden', 'true');
	}
	if (tip.parentElement !== root) root.append(tip);
	return tip;
}

function render(element: HTMLDivElement, content: TooltipContent) {
	element.replaceChildren();
	const label = document.createElement('span');
	label.className = 'studio-tooltip-label';
	label.textContent = content.label;
	element.append(label);
	if (content.shortcut) {
		const shortcut = document.createElement('kbd');
		shortcut.className = 'studio-tooltip-shortcut';
		shortcut.textContent = content.shortcut;
		element.append(shortcut);
	}
	if (content.detail) {
		const detail = document.createElement('span');
		detail.className = 'studio-tooltip-detail';
		detail.textContent = content.detail;
		element.append(detail);
	}
}

function clamp(value: number, min: number, max: number): number {
	return Math.min(Math.max(value, min), Math.max(min, max));
}

function place(element: HTMLDivElement, anchor: DOMRect, placement: TooltipPlacement) {
	const { width, height } = element.getBoundingClientRect();
	const centerX = anchor.left + anchor.width / 2 - width / 2;
	const centerY = anchor.top + anchor.height / 2 - height / 2;
	const positions: Record<TooltipPlacement, { left: number; top: number }> = {
		top: { left: centerX, top: anchor.top - height - GAP },
		bottom: { left: centerX, top: anchor.bottom + GAP },
		right: { left: anchor.right + GAP, top: centerY },
		left: { left: anchor.left - width - GAP, top: centerY }
	};
	const { left, top } = positions[placement];
	element.style.left = `${clamp(left, VIEWPORT_MARGIN, innerWidth - width - VIEWPORT_MARGIN)}px`;
	element.style.top = `${clamp(top, VIEWPORT_MARGIN, innerHeight - height - VIEWPORT_MARGIN)}px`;
}

function normalize(content: TooltipContent | string): TooltipContent {
	return typeof content === 'string' ? { label: content } : content;
}

export function tooltip(
	content: TooltipContent | string | undefined,
	placement: TooltipPlacement = 'bottom'
): Attachment<HTMLElement> {
	return (host) => {
		if (!content) return;
		const resolved = normalize(content);
		let timer: ReturnType<typeof setTimeout> | undefined;
		let visible = false;

		function show() {
			const element = ensureTip(host);
			render(element, resolved);
			element.dataset.visible = 'true';
			place(element, host.getBoundingClientRect(), placement);
			visible = true;
		}

		function hide() {
			clearTimeout(timer);
			timer = undefined;
			if (!visible || !tip) return;
			delete tip.dataset.visible;
			visible = false;
			lastHiddenAt = performance.now();
		}

		function schedule() {
			clearTimeout(timer);
			const warm = performance.now() - lastHiddenAt < WARM_WINDOW;
			timer = setTimeout(show, warm ? WARM_DELAY : SHOW_DELAY);
		}

		host.addEventListener('pointerenter', schedule);
		host.addEventListener('pointerleave', hide);
		host.addEventListener('pointerdown', hide);
		host.addEventListener('focusin', schedule);
		host.addEventListener('focusout', hide);
		host.addEventListener('keydown', hide);
		return () => {
			hide();
			host.removeEventListener('pointerenter', schedule);
			host.removeEventListener('pointerleave', hide);
			host.removeEventListener('pointerdown', hide);
			host.removeEventListener('focusin', schedule);
			host.removeEventListener('focusout', hide);
			host.removeEventListener('keydown', hide);
		};
	};
}
