<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import CitationDialog from './CitationDialog.svelte';
	import RemoveSourceDialog from './RemoveSourceDialog.svelte';
	import SourceDialog from './SourceDialog.svelte';
	import type { SourceDialogRequest } from './studio-sources.svelte.ts';

	interface Props {
		request: SourceDialogRequest;
	}

	let { request }: Props = $props();

	const session = getStudioSession();

	function close() {
		session.sources.close(request);
	}
</script>

{#if request.kind === 'citation'}
	<CitationDialog textEditor={request.textEditor} onclose={close} />
{:else if request.kind === 'remove-source'}
	<RemoveSourceDialog sourceId={request.sourceId} onclose={close} />
{:else}
	<SourceDialog sourceId={request.sourceId} onclose={close} />
{/if}
