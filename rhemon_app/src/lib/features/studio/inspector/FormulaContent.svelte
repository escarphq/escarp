<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import FormulaEditor from '../formulas/FormulaEditor.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import CaptionSection from './CaptionSection.svelte';

	interface Props {
		id: NodeId;
		node: DocumentNode;
	}

	let { id, node }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;
</script>

{#key id}
	<FormulaEditor
		{id}
		{node}
		store={editor.store}
		disabled={editor.readerPreview}
		onleave={() => session.focusCanvas()}
	/>
{/key}
<CaptionSection {id} {node} />
