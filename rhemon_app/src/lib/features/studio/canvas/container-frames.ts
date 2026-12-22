// SPDX-License-Identifier: AGPL-3.0-only

import {
	mapLayoutContainers,
	resolveFrame,
	resolveLayout
} from '#lib/features/documents/layout.ts';
import type { DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	Frame,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { rotatePoint } from './geometry.ts';

export function toParentFrame(frame: Frame, container: Frame, canvasWidth: number): Frame {
	const scale = container.width / canvasWidth;
	const rotation = container.rotation ?? 0;
	const half = { x: container.width / 2, y: container.height / 2 };
	const width = frame.width * scale;
	const height = frame.height * scale;
	const offset = rotatePoint(
		{
			x: (frame.x + frame.width / 2) * scale - half.x,
			y: (frame.y + frame.height / 2) * scale - half.y
		},
		rotation
	);
	return {
		...frame,
		x: container.x + half.x + offset.x - width / 2,
		y: container.y + half.y + offset.y - height / 2,
		width,
		height,
		rotation: (frame.rotation ?? 0) + rotation
	};
}

export function toChildFrame(frame: Frame, container: Frame, canvasWidth: number): Frame {
	const scale = container.width / canvasWidth;
	const rotation = container.rotation ?? 0;
	const half = { x: container.width / 2, y: container.height / 2 };
	const offset = rotatePoint(
		{
			x: frame.x + frame.width / 2 - container.x - half.x,
			y: frame.y + frame.height / 2 - container.y - half.y
		},
		-rotation
	);
	const width = frame.width / scale;
	const height = frame.height / scale;
	return {
		...frame,
		x: (offset.x + half.x) / scale - width / 2,
		y: (offset.y + half.y) / scale - height / 2,
		width,
		height,
		rotation: (frame.rotation ?? 0) - rotation
	};
}

interface ContainerLink {
	frame: Frame;
	canvasWidth: number;
}

function listContainerChain(
	document: ArticleDocument,
	containers: ReadonlyMap<NodeId, NodeId>,
	containerId: NodeId,
	breakpoint: Breakpoint
): ContainerLink[] | undefined {
	const chain: ContainerLink[] = [];
	for (let id = containerId; id !== document.root;) {
		const parentId = containers.get(id);
		if (parentId === undefined) return undefined;
		const canvas = resolveLayout(document.nodes[id], breakpoint);
		const parentLayout = resolveLayout(document.nodes[parentId], breakpoint);
		if (!canvas || !parentLayout) return undefined;
		const frame = resolveFrame(document.nodes[id].frames as Frames | undefined, parentLayout);
		if (!frame) return undefined;
		chain.push({ frame, canvasWidth: canvas.width });
		id = parentId;
	}
	return chain;
}

export class FrameRelocation {
	readonly #document: ArticleDocument;
	readonly #containers: ReadonlyMap<NodeId, NodeId>;

	constructor(document: ArticleDocument, tree: DocumentTree) {
		this.#document = document;
		this.#containers = mapLayoutContainers(document, tree);
	}

	readFrame(id: NodeId, breakpoint: Breakpoint): Frame | undefined {
		const containerId = this.#containers.get(id);
		if (containerId === undefined) return undefined;
		const layout = resolveLayout(this.#document.nodes[containerId], breakpoint);
		return layout && resolveFrame(this.#document.nodes[id].frames as Frames | undefined, layout);
	}

	toDocumentFrame(id: NodeId, breakpoint: Breakpoint): Frame | undefined {
		const containerId = this.#containers.get(id);
		const frame = this.readFrame(id, breakpoint);
		if (containerId === undefined || !frame) return undefined;
		const chain = listContainerChain(this.#document, this.#containers, containerId, breakpoint);
		return chain?.reduce(
			(current, link) => toParentFrame(current, link.frame, link.canvasWidth),
			frame
		);
	}

	toContainerFrame(frame: Frame, containerId: NodeId, breakpoint: Breakpoint): Frame | undefined {
		const chain = listContainerChain(this.#document, this.#containers, containerId, breakpoint);
		return chain?.reduceRight(
			(current, link) => toChildFrame(current, link.frame, link.canvasWidth),
			frame
		);
	}
}
