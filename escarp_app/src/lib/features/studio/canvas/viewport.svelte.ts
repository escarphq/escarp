// SPDX-License-Identifier: AGPL-3.0-only

import type { Point } from './geometry.ts';

export interface Size {
	width: number;
	height: number;
}

const MIN_ZOOM = 0.1;
const MAX_ZOOM = 8;
const FIT_PADDING = 32;

function clampZoom(zoom: number): number {
	return Math.min(Math.max(zoom, MIN_ZOOM), MAX_ZOOM);
}

export class Viewport {
	zoom = $state(1);
	x = $state(0);
	y = $state(0);
	width = $state(0);
	height = $state(0);

	toStage(screen: Point): Point {
		return { x: (screen.x - this.x) / this.zoom, y: (screen.y - this.y) / this.zoom };
	}

	toScreen(stage: Point): Point {
		return { x: this.x + stage.x * this.zoom, y: this.y + stage.y * this.zoom };
	}

	zoomAt(anchor: Point, zoom: number) {
		const next = clampZoom(zoom);
		const stageAnchor = this.toStage(anchor);
		this.zoom = next;
		this.x = anchor.x - stageAnchor.x * next;
		this.y = anchor.y - stageAnchor.y * next;
	}

	zoomBy(factor: number, anchor: Point = this.center()) {
		this.zoomAt(anchor, this.zoom * factor);
	}

	panBy(dx: number, dy: number) {
		this.x += dx;
		this.y += dy;
	}

	center(): Point {
		return { x: this.width / 2, y: this.height / 2 };
	}

	fitWidth(contentWidth: number) {
		const available = this.width - 2 * FIT_PADDING;
		this.zoom = clampZoom(Math.min(1, available / contentWidth));
		this.x = (this.width - contentWidth * this.zoom) / 2;
		this.y = FIT_PADDING;
	}

	fit(content: Size) {
		const zoom = Math.min(
			(this.width - 2 * FIT_PADDING) / content.width,
			(this.height - 2 * FIT_PADDING) / content.height
		);
		this.zoom = clampZoom(zoom);
		this.x = (this.width - content.width * this.zoom) / 2;
		this.y = (this.height - content.height * this.zoom) / 2;
	}
}
