// SPDX-License-Identifier: AGPL-3.0-only

import type { LibraryMedia } from '#lib/features/media/library-api.ts';
import type { Size } from '../canvas/viewport.svelte.ts';
import { DEFAULT_IMAGE_SIZE, type InsertionSpot } from './figures.ts';
import type { MediaUpload, MediaUploads } from './media-uploads.svelte.ts';

const MAX_OFFSETS = 8;
const FILE_OFFSET = 24;

export class CanvasUpload {
	readonly upload: MediaUpload;
	readonly spot: InsertionSpot;
	size = $state.raw<Size>(DEFAULT_IMAGE_SIZE);

	constructor(upload: MediaUpload, spot: InsertionSpot) {
		this.upload = upload;
		this.spot = spot;
	}
}

function offsetSpot(spot: InsertionSpot, index: number): InsertionSpot {
	if (typeof spot === 'string') return spot;
	const offset = (index % MAX_OFFSETS) * FILE_OFFSET;
	return { ...spot, center: { x: spot.center.x + offset, y: spot.center.y + offset } };
}

export class CanvasUploads {
	readonly #uploads: MediaUploads;
	readonly #insert: (media: LibraryMedia, spot: InsertionSpot) => void;
	#added = $state.raw<readonly CanvasUpload[]>([]);

	readonly pending: readonly CanvasUpload[] = $derived.by(() =>
		this.#added.filter(({ upload }) => this.#uploads.all.includes(upload))
	);

	constructor(uploads: MediaUploads, insert: (media: LibraryMedia, spot: InsertionSpot) => void) {
		this.#uploads = uploads;
		this.#insert = insert;
	}

	add(files: Iterable<File>, spot: InsertionSpot) {
		const added = [...files].map((file, index) => this.#start(file, offsetSpot(spot, index)));
		this.#added = [...this.pending, ...added];
	}

	#start(file: File, spot: InsertionSpot): CanvasUpload {
		const upload = this.#uploads.add(file, {
			onReady: (media) => this.#insert(media, spot),
			onPreview: (size) => (placed.size = size)
		});
		const placed = new CanvasUpload(upload, spot);
		return placed;
	}
}
