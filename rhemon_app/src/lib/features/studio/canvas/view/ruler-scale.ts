// SPDX-License-Identifier: AGPL-3.0-only

export interface RulerTick {
	offset: number;
	value: number;
	major: boolean;
}

export interface RulerProjection {
	origin: number;
	scale: number;
	length: number;
}

const STEP_MANTISSAS = [1, 2, 5] as const;
const MIN_STEP = 1;
const MIN_LABEL_SPACING = 56;
const MIN_MINOR_SPACING = 5;

export function chooseRulerStep(scale: number, minSpacing: number = MIN_LABEL_SPACING): number {
	if (!(scale > 0)) return MIN_STEP;
	const minimum = Math.max(minSpacing / scale, MIN_STEP);
	let magnitude = 10 ** Math.floor(Math.log10(minimum));
	for (;;) {
		for (const mantissa of STEP_MANTISSAS) {
			const step = mantissa * magnitude;
			if (step >= minimum) return step;
		}
		magnitude *= 10;
	}
}

function minorDivisions(step: number): number {
	const mantissa = Math.round(step / 10 ** Math.floor(Math.log10(step)));
	return mantissa === 2 ? 4 : 5;
}

export function listRulerTicks({ origin, scale, length }: RulerProjection): RulerTick[] {
	if (!(scale > 0) || !(length > 0)) return [];
	const step = chooseRulerStep(scale);
	const divisions = minorDivisions(step);
	const minorStep = step / divisions;
	const showMinor = minorStep >= MIN_STEP && minorStep * scale >= MIN_MINOR_SPACING;
	const unit = showMinor ? minorStep : step;
	const unitsAt = (offset: number) => (offset - origin) / scale / unit;
	const first = Math.ceil(unitsAt(0));
	const last = Math.floor(unitsAt(length));
	const ticks: RulerTick[] = [];
	for (let index = first; index <= last; index += 1) {
		const value = index * unit;
		const major = !showMinor || index % divisions === 0;
		ticks.push({ offset: origin + value * scale, value, major });
	}
	return ticks;
}

export function formatRulerValue(value: number): string {
	const rounded = Math.round(value);
	return String(Object.is(rounded, -0) ? 0 : rounded);
}
