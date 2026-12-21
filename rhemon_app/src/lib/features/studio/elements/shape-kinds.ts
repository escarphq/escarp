// SPDX-License-Identifier: AGPL-3.0-only

import ArrowBigRight from '@lucide/svelte/icons/arrow-big-right';
import ArrowLeftRight from '@lucide/svelte/icons/arrow-left-right';
import ChevronRight from '@lucide/svelte/icons/chevron-right';
import Circle from '@lucide/svelte/icons/circle';
import Cross from '@lucide/svelte/icons/cross';
import Diamond from '@lucide/svelte/icons/diamond';
import Hexagon from '@lucide/svelte/icons/hexagon';
import MessageSquare from '@lucide/svelte/icons/message-square';
import Octagon from '@lucide/svelte/icons/octagon';
import Pentagon from '@lucide/svelte/icons/pentagon';
import Shapes from '@lucide/svelte/icons/shapes';
import Square from '@lucide/svelte/icons/square';
import Star from '@lucide/svelte/icons/star';
import Triangle from '@lucide/svelte/icons/triangle';
import TriangleRight from '@lucide/svelte/icons/triangle-right';
import type { ShapeKind } from '#lib/features/documents/types.ts';
import { m } from '#lib/paraglide/messages.js';

interface ShapeDescription {
	icon: typeof Shapes;
	describe: () => string;
}

const SHAPES: Readonly<Record<ShapeKind, ShapeDescription>> = {
	rectangle: { icon: Square, describe: m.studio_tool_rectangle },
	ellipse: { icon: Circle, describe: m.studio_tool_ellipse },
	triangle: { icon: Triangle, describe: m.studio_shape_triangle },
	'right-triangle': { icon: TriangleRight, describe: m.studio_shape_right_triangle },
	diamond: { icon: Diamond, describe: m.studio_shape_diamond },
	parallelogram: { icon: Shapes, describe: m.studio_shape_parallelogram },
	trapezoid: { icon: Shapes, describe: m.studio_shape_trapezoid },
	pentagon: { icon: Pentagon, describe: m.studio_shape_pentagon },
	hexagon: { icon: Hexagon, describe: m.studio_shape_hexagon },
	octagon: { icon: Octagon, describe: m.studio_shape_octagon },
	star: { icon: Star, describe: m.studio_shape_star },
	arrow: { icon: ArrowBigRight, describe: m.studio_shape_arrow },
	'double-arrow': { icon: ArrowLeftRight, describe: m.studio_shape_double_arrow },
	chevron: { icon: ChevronRight, describe: m.studio_shape_chevron },
	cross: { icon: Cross, describe: m.studio_shape_cross },
	'speech-bubble': { icon: MessageSquare, describe: m.studio_shape_speech_bubble }
};

export function describeShape(shape: ShapeKind): string {
	return SHAPES[shape].describe();
}

export function resolveShapeIcon(shape: ShapeKind): typeof Shapes {
	return SHAPES[shape].icon;
}
