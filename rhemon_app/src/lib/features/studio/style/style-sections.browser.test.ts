// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { setNodeField } from '#lib/features/documents/operations.ts';
import type { NodeId, NodeStyle } from '#lib/features/documents/types.ts';
import { insertShape } from '../canvas/actions.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { createMedia, FakeMediaServer, mediaId } from '../media/fake-media.ts';
import { listPublishBlockers } from '../media/publish-blockers.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;

let session: StudioSession;

async function openStudio() {
	const server = new FakeDraftServer();
	const media = new FakeMediaServer();
	media.add(
		createMedia(1, {
			attribution: {
				description: 'Granite wall',
				creator: 'Ada',
				sourceUrl: null,
				license: 'cc-by-4.0',
				licenseUrl: null
			}
		})
	);
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: () => createNewDocument(generateUuidV7, 'article')
	};
	const result = await openDocument({ kind: 'new', id: 'new-1' }, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	const StudioPage: Component = (internals) => {
		session = new StudioSession({
			opening: result.opening,
			services,
			mediaApi: media,
			onBound: () => undefined,
			onSignedIn: () => undefined,
			reopen: () => undefined,
			reloadAfterRedaction: () => undefined,
			redactionReloaded: false
		});
		setStudioSession(session);
		return StudioShell(internals, {});
	};
	await openPage(WINDOW_WIDTH, StudioPage, {});
}

function readStyle(id: NodeId): NodeStyle | undefined {
	return session.editor.document.nodes[id].style as NodeStyle | undefined;
}

function undo() {
	session.editor.store.undo();
}

async function openDesignTab() {
	await page.getByRole('tab', { name: 'Design' }).click();
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openStudio();
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

function selectTitle(): NodeId {
	const { titleHeadingId } = session;
	if (!titleHeadingId) throw new Error('The title is missing');
	session.editor.selection.replace([titleHeadingId]);
	return titleHeadingId;
}

function findProperty(name: string) {
	return page.getByRole('group', { name, exact: true });
}

describe('typography', () => {
	it('changes, undoes and resets the text of an element', async () => {
		await openDesignTab();
		const title = selectTitle();

		await page.getByRole('radio', { name: 'Sans' }).click();
		await userEvent.keyboard('{ArrowRight}{ArrowRight}');
		expect(readStyle(title)).toEqual({ typography: { font: 'serif' } });

		await page.getByRole('textbox', { name: 'Size', exact: true }).fill('80');
		await userEvent.keyboard('{Enter}');
		expect(readStyle(title)).toEqual({ typography: { font: 'serif', size: 80 } });

		undo();
		expect(readStyle(title)).toEqual({ typography: { font: 'serif' } });
		await page.getByRole('button', { name: 'Reset typography' }).click();
		expect(readStyle(title)).toBeUndefined();
	});

	it('shows mixed values and applies one value to the whole selection', async () => {
		await openDesignTab();
		const title = selectTitle();
		insertShape(session.editor, 'rectangle');
		const [rectangle] = session.editor.selection.ids;
		session.editor.store.commit({
			label: 'Round',
			operations: [setNodeField(title, 'style', { radius: 20 })]
		});
		session.editor.selection.replace([title, rectangle]);

		const radius = page.getByRole('textbox', { name: 'Corner radius' });
		await expect.element(radius).toHaveValue('');
		await expect.element(radius).toHaveAttribute('placeholder', 'Mixed');
		await radius.fill('8');
		await userEvent.keyboard('{Enter}');
		expect(readStyle(title)).toEqual({ radius: 8 });
		expect(readStyle(rectangle)).toEqual({ radius: 8 });
	});
});

describe('background', () => {
	it('edits a gradient of the page with the keyboard', async () => {
		await openDesignTab();
		const { root } = session.editor.document;
		await findProperty('Gradient').getByRole('button', { name: 'Add gradient' }).click();
		const readStops = () => readStyle(root)?.background?.gradient?.stops ?? [];
		const initial = readStops();
		expect(initial).toHaveLength(2);

		await page.getByRole('button', { name: 'Add color stop' }).click();
		expect(readStops().map(({ position }) => position)).toEqual([0, 0.5, 1]);

		const middle = page.getByRole('slider', { name: 'Color stop 2' });
		(middle.element() as HTMLElement).focus();
		await userEvent.keyboard('{ArrowRight}{ArrowRight}{ArrowRight}');
		expect(readStops()[1].position).toBeCloseTo(0.53);
		await expect.element(middle).toHaveFocus();
		undo();
		expect(readStops()[1].position).toBe(0.5);

		await page.getByRole('radio', { name: 'Radial' }).click();
		(middle.element() as HTMLElement).focus();
		await userEvent.keyboard('{Delete}');
		expect(readStops()).toEqual(initial);
		expect(readStyle(root)?.background?.gradient?.type).toBe('radial');
	});

	it('previews a dragged stop and records the drag as one step', async () => {
		await openDesignTab();
		const { root } = session.editor.document;
		await findProperty('Gradient').getByRole('button', { name: 'Add gradient' }).click();
		const added = readStyle(root);
		const stop = page.getByRole('slider', { name: 'Color stop 1' }).element() as HTMLElement;
		let pointerId = 0;
		stop.addEventListener(
			'pointerover',
			(event) => {
				pointerId = event.pointerId;
			},
			{ once: true }
		);
		await userEvent.hover(stop);
		const { left, top, width, height } = stop.getBoundingClientRect();
		const point = { clientX: left + width / 2, clientY: top + height / 2, pointerId, button: 0 };
		const move = (type: string, distance: number) =>
			stop.dispatchEvent(
				new PointerEvent(type, { ...point, clientX: point.clientX + distance, bubbles: true })
			);

		move('pointerdown', 0);
		move('pointermove', 40);
		move('pointermove', 80);
		const previewed = readStyle(root);
		expect(previewed).not.toEqual(added);
		expect(session.editor.store.committedDocument.nodes[root].style).toEqual(added);
		move('pointerup', 80);
		expect(session.editor.store.committedDocument.nodes[root].style).toEqual(previewed);
		undo();
		expect(readStyle(root)).toEqual(added);
	});

	it('takes the background image from the media library and blocks unreleased media', async () => {
		await openDesignTab();
		const title = selectTitle();
		await findProperty('Image').getByRole('button', { name: 'Add image' }).click();
		await expect.element(page.getByText('Choose an image for the background.')).toBeVisible();
		await page.getByRole('button', { name: 'Use this image' }).first().click();

		expect(readStyle(title)).toEqual({
			background: { image: { media: mediaId(1), fit: 'cover' } }
		});
		await expect
			.element(page.getByText('Choose an image for the background.'))
			.not.toBeInTheDocument();
		const { document, tree } = session.editor;
		const blockers = listPublishBlockers(document, tree.order, (id) =>
			session.media.store.find(id)
		);
		expect(blockers).toMatchObject([{ nodeId: title, releasable: true }]);

		await page.getByRole('radio', { name: 'Tile' }).click();
		expect(readStyle(title)?.background?.image?.fit).toBe('tile');
		await findProperty('Image').getByRole('button', { name: 'Remove image' }).click();
		expect(readStyle(title)).toBeUndefined();
	});
});
