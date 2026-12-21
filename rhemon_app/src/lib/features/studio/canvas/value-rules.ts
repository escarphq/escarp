// SPDX-License-Identifier: AGPL-3.0-only

import { resolveColor } from '#lib/features/documents/colors.ts';
import type { NumberRange } from '#lib/features/documents/node-style.ts';
import { isLongerThan } from '#lib/features/documents/plain-text.ts';

export type Rule = (value: unknown) => boolean;

export type FieldRules = Readonly<Record<string, Rule>>;

const CONTROL_CHARACTER = /\p{Cc}/u;
const MAX_ID_LENGTH = 64;

export function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function createRecordRule(required: FieldRules, optional: FieldRules = {}): Rule {
	const rules = new Map(Object.entries({ ...required, ...optional }));
	const requiredFields = Object.keys(required);
	return (value) =>
		isRecord(value) &&
		requiredFields.every((field) => Object.hasOwn(value, field) && value[field] !== undefined) &&
		Object.entries(value).every(
			([field, entry]) => entry === undefined || rules.get(field)?.(entry) === true
		);
}

export function createVariantRule(variants: Readonly<Record<string, Rule>>, field = 'type'): Rule {
	const rules = new Map(Object.entries(variants));
	return (value) => {
		const variant = isRecord(value) ? value[field] : undefined;
		return typeof variant === 'string' && rules.get(variant)?.(value) === true;
	};
}

export function createListRule(entry: Rule, min = 0, max = Infinity): Rule {
	return (value) =>
		Array.isArray(value) && value.length >= min && value.length <= max && value.every(entry);
}

export function createNumberRule({ min, max }: NumberRange): Rule {
	return (value) => typeof value === 'number' && value >= min && value <= max;
}

export function createPositiveRule(max: number): Rule {
	return (value) => typeof value === 'number' && value > 0 && value <= max;
}

export function createIntegerRule(min: number, max: number): Rule {
	return (value) => Number.isInteger(value) && (value as number) >= min && (value as number) <= max;
}

export function createChoiceRule(...choices: readonly string[]): Rule {
	return (value) => typeof value === 'string' && choices.includes(value);
}

export function createTextRule(maxLength: number, accepts: (text: string) => boolean): Rule {
	return (value) => typeof value === 'string' && !isLongerThan(value, maxLength) && accepts(value);
}

export function createLineRule(maxLength: number): Rule {
	return createTextRule(maxLength, (text) => !CONTROL_CHARACTER.test(text));
}

export function isText(value: unknown): boolean {
	return typeof value === 'string';
}

export function isFlag(value: unknown): boolean {
	return typeof value === 'boolean';
}

export function isColor(value: unknown): boolean {
	return resolveColor(value) !== undefined;
}

export function isElementId(value: unknown): boolean {
	return typeof value === 'string' && value !== '' && value.length <= MAX_ID_LENGTH;
}
