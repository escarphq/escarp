<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import Dialog from '../ui/Dialog.svelte';

	const session = getStudioSession();
</script>

<Dialog
	title={m.studio_sync_paused_redacted_label()}
	onclose={() => (session.redactionNoticeOpen = false)}
>
	<p>{m.studio_redaction_reloaded()}</p>
</Dialog>
