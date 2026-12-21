<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { onMount, untrack } from 'svelte';
	import { beforeNavigate, goto } from '$app/navigation';
	import { listFigureMedia } from '#lib/features/media/document-media.ts';
	import StudioShell from './shell/StudioShell.svelte';
	import {
		setStudioSession,
		StudioSession,
		type StudioSessionOptions
	} from './session/studio-session.svelte.ts';

	const DISCARD_PROMPT = m.studio_leave_discard();
	const KEPT_PROMPT = m.studio_leave_kept();
	const UPLOADS_PROMPT = m.studio_leave_uploads();
	const LEAVE_SAVE_LIMIT_MS = 8000;

	type BeforeNavigate = Parameters<Parameters<typeof beforeNavigate>[0]>[0];

	let options: StudioSessionOptions = $props();

	const session = setStudioSession(new StudioSession(untrack(() => options)));
	const { editor, media, sync } = session;

	let leaving = false;

	const documentMedia = $derived(listFigureMedia(editor.document).join(','));

	$effect(() => {
		const ids = documentMedia === '' ? [] : documentMedia.split(',');
		untrack(() => void media.store.ensure(ids));
	});

	$effect(() => {
		if (sync.pause) session.draftDecisionOpen = true;
	});

	beforeNavigate((navigation) => {
		if (navigation.shallow) return;
		session.finishTextEdit();
		if (leaving || (!sync.unsaved && !media.uploads.unfinished)) return;
		navigation.cancel();
		if (navigation.type === 'leave') sync.storeBeforeUnload();
		else void saveAndLeave(navigation);
	});

	async function saveAndLeave(navigation: BeforeNavigate) {
		if (media.uploads.unfinished && !confirm(UPLOADS_PROMPT)) return;
		await sync.storeNow();
		await Promise.race([
			sync.flush(),
			new Promise((resolve) => setTimeout(resolve, LEAVE_SAVE_LIMIT_MS))
		]);
		if (sync.unsaved && !confirm(sync.storedLocally ? KEPT_PROMPT : DISCARD_PROMPT)) return;
		leaving = true;
		if (navigation.type === 'popstate') history.go(navigation.delta);
		else if (navigation.to) {
			// eslint-disable-next-line svelte/no-navigation-without-resolve
			await goto(navigation.to.url);
		}
	}

	function handleVisibility() {
		if (document.visibilityState === 'hidden') {
			sync.storeBeforeUnload();
			void sync.flush();
		} else {
			void resume();
		}
	}

	async function resume() {
		await sync.resume();
		void media.revalidate();
	}

	onMount(() => {
		void session.profile?.loadHeader();
		return () => {
			media.dispose();
			sync.dispose();
		};
	});
</script>

<svelte:window
	ononline={() => {
		sync.retryNow();
		media.store.keepPolling();
	}}
	onfocus={() => void resume()}
	onpagehide={() => sync.storeBeforeUnload()}
/>
<svelte:document onvisibilitychange={handleVisibility} />

<StudioShell />
