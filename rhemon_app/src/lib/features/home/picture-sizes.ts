// SPDX-License-Identifier: AGPL-3.0-only

export const PREVIEW_ASPECT_RATIO = 3 / 2;

export interface SizeRule {
	condition?: string;
	width: string;
}

export function formatSizes(rules: readonly SizeRule[], scale: number): string {
	return rules
		.map(({ condition, width }) => {
			const drawn = scale === 1 ? width : `calc(${width} * ${Math.round(scale * 10000) / 10000})`;
			return condition ? `${condition} ${drawn}` : drawn;
		})
		.join(', ');
}
