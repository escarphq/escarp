<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import StudioShell from './shell/StudioShell.svelte';
	import {
		setStudioSession,
		StudioSession,
		type StudioSessionOptions
	} from './session/studio-session.svelte.ts';

	const DISCARD_PROMPT = 'Leave Studio? Your unsaved changes will be lost.';

	let options: StudioSessionOptions = $props();

	const session = setStudioSession(new StudioSession(untrack(() => options)));

	beforeNavigate((navigation) => {
		if (!session.dirty) return;
		if (navigation.type === 'leave' || !confirm(DISCARD_PROMPT)) navigation.cancel();
	});
</script>

<StudioShell />
