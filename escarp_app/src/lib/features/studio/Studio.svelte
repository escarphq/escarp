<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import StudioShell from './shell/StudioShell.svelte';
	import {
		setStudioSession,
		StudioSession,
		type StudioSessionOptions
	} from './session/studio-session.svelte.ts';

	let options: StudioSessionOptions = $props();

	setStudioSession(new StudioSession(untrack(() => options)));
</script>

<StudioShell />
