// SPDX-License-Identifier: AGPL-3.0-only

type ValueCheck = (value: string) => string | undefined;

const MAX_LENGTH_EM = 40;
const MIN_LENGTH_EM = -10;
const MIN_FONT_SIZE_EM = 0.3;
const MAX_FONT_SIZE_EM = 3;

const LENGTH = /^([+-]?(?:\d+\.?\d*|\.\d+))(em|ex|px|pt|mm|cm|in)?$/;
const COLOR = /^(?:#(?:[\da-f]{3}|[\da-f]{6}|[\da-f]{8})|[a-z]{3,20})$/i;
const BORDER = /^(\S+) (solid|dashed|double)(?: (\S+))?$/;

const EM_PER_UNIT: Readonly<Record<string, number>> = {
	em: 1,
	ex: 0.5,
	px: 1 / 16,
	pt: 1 / 12,
	mm: 0.24,
	cm: 2.4,
	in: 6
};

function lengthBetween(min: number, max: number): ValueCheck {
	return (value) => {
		const match = LENGTH.exec(value);
		if (!match) return undefined;
		const [, number, unit] = match;
		if (unit === undefined) return Number(number) === 0 ? '0' : undefined;
		const size = Number(number) * EM_PER_UNIT[unit];
		if (size > max) return `${max}em`;
		return size < min ? `${min}em` : value;
	};
}

function oneOf(...accepted: readonly string[]): ValueCheck {
	return (value) => (accepted.includes(value) ? value : undefined);
}

const checkLength = lengthBetween(MIN_LENGTH_EM, MAX_LENGTH_EM);
const checkSize = lengthBetween(0, MAX_LENGTH_EM);
const checkFontSize = lengthBetween(MIN_FONT_SIZE_EM, MAX_FONT_SIZE_EM);
const checkFlag = oneOf('true', 'false');
const checkScriptLevel = oneOf('0', '1', '2', '3');
const checkColor: ValueCheck = (value) => (COLOR.test(value) ? value : undefined);

const checkPadding: ValueCheck = (value) => {
	const sizes = value.split(' ').map(checkSize);
	return sizes.length <= 4 && sizes.every((size) => size !== undefined)
		? sizes.join(' ')
		: undefined;
};

const checkBorder: ValueCheck = (value) => {
	const match = BORDER.exec(value.trim());
	if (!match) return undefined;
	const [, width, line, color] = match;
	const checkedWidth = checkSize(width);
	if (checkedWidth === undefined) return undefined;
	const checkedColor = color === undefined ? 'currentcolor' : checkColor(color);
	return checkedColor && `${checkedWidth} ${line} ${checkedColor}`;
};

const ATTRIBUTES: ReadonlyMap<string, ValueCheck> = new Map([
	['accent', checkFlag],
	['accentunder', checkFlag],
	['depth', checkSize],
	['displaystyle', checkFlag],
	['fence', checkFlag],
	['form', oneOf('prefix', 'infix', 'postfix')],
	['height', checkSize],
	['largeop', checkFlag],
	['linethickness', checkSize],
	['lspace', checkLength],
	['mathbackground', checkColor],
	['mathcolor', checkColor],
	['mathsize', checkFontSize],
	['mathvariant', oneOf('normal')],
	['maxsize', checkSize],
	['minsize', checkSize],
	['movablelimits', checkFlag],
	['rspace', checkLength],
	['scriptlevel', checkScriptLevel],
	['separator', checkFlag],
	['stretchy', checkFlag],
	['symmetric', checkFlag],
	['voffset', checkLength],
	['width', checkSize]
]);

const STYLE_PROPERTIES: ReadonlyMap<string, readonly [property: string, check: ValueCheck]> =
	new Map([
		['border', ['border', checkBorder]],
		['borderBottom', ['border-bottom', checkBorder]],
		['borderLeft', ['border-left', checkBorder]],
		['borderRight', ['border-right', checkBorder]],
		['borderTop', ['border-top', checkBorder]],
		['bottom', ['bottom', oneOf('0')]],
		['color', ['color', checkColor]],
		['display', ['display', oneOf('flex')]],
		['fontWeight', ['font-weight', oneOf('bold', 'normal')]],
		['font-weight', ['font-weight', oneOf('bold', 'normal')]],
		['font-style', ['font-style', oneOf('italic', 'normal')]],
		['justifyContent', ['justify-content', oneOf('center')]],
		['marginLeft', ['margin-left', checkLength]],
		['mathDepth', ['math-depth', oneOf('0', '1', '2')]],
		['math-depth', ['math-depth', oneOf('0', '1', '2')]],
		['padding', ['padding', checkPadding]],
		['paddingBottom', ['padding-bottom', checkSize]],
		['paddingLeft', ['padding-left', checkSize]],
		['paddingRight', ['padding-right', checkSize]],
		['paddingTop', ['padding-top', checkSize]],
		['position', ['position', oneOf('relative', 'absolute')]],
		['right', ['right', oneOf('0')]],
		['textAlign', ['text-align', oneOf('left', 'right', 'center')]],
		['transform', ['transform', oneOf('scaleX(-1)')]],
		['width', ['width', oneOf('100%', '50%', '7.5%')]]
	]);

function isPresent(value: unknown): boolean {
	return value !== undefined && value !== null;
}

export function checkMathAttribute(name: string, value: unknown): string | undefined {
	return isPresent(value) ? ATTRIBUTES.get(name)?.(String(value)) : undefined;
}

export function formatMathStyle(style: Readonly<Record<string, unknown>>): string {
	return Object.entries(style)
		.flatMap(([name, value]) => {
			const entry = STYLE_PROPERTIES.get(name);
			const checked = isPresent(value) ? entry?.[1](String(value)) : undefined;
			return entry && checked !== undefined ? [`${entry[0]}: ${checked}`] : [];
		})
		.join('; ');
}
