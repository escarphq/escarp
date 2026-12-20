<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { beforeNavigate, goto } from '$app/navigation';
	import { listFigureMedia } from '#lib/features/media/document-media.ts';
	import StudioShell from './shell/StudioShell.svelte';
	import {
		setStudioSession,
		StudioSession,
		type StudioSessionOptions
	} from './session/studio-session.svelte.ts';

	const DISCARD_PROMPT = 'Leave Studio? Your unsaved changes will be lost.';
	const KEPT_PROMPT =
		'Your changes could not be saved to Rhemon. They are kept in this browser, and Studio restores them when you open this draft again. Leave anyway?';
	const UPLOADS_PROMPT = 'Leave Studio? Uploads in progress will be cancelled.';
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
		const pause = sync.pause;
		if (pause && (pause.kind !== 'signed-out' || untrack(() => sync.account) !== null)) {
			session.draftDecisionOpen = true;
		}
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
		const wasAnonymous = sync.account === null;
		const unchanged = !sync.unsaved;
		await sync.resume();
		void media.revalidate();
		if (wasAnonymous && unchanged && sync.account !== null && !sync.unsaved) session.reopen();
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
