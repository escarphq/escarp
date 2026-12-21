<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { commitShapeFills, previewShapeFills } from './inspector-actions.ts';
	import PaintSection from './PaintSection.svelte';

	interface Props {
		ids: readonly NodeId[];
	}

	let { ids }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const paints = $derived(
		new Map(ids.map((id) => [id, editor.document.nodes[id]?.fill as string | undefined]))
	);
	const reason = $derived(editor.editable ? undefined : session.freeLayoutReason());
</script>

<PaintSection
	title={m.studio_inspector_fill()}
	{paints}
	disabled={reason !== undefined}
	{reason}
	onpreview={(fills: Map<NodeId, string>) => previewShapeFills(editor, fills)}
	oncancel={() => editor.store.cancelPreview()}
	oncommit={(fills: Map<NodeId, string | undefined>) => commitShapeFills(editor, fills)}
/>
