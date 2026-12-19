<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { setPathAlt } from '../drawing/path-actions.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import TextField from '../ui/TextField.svelte';

	interface Props {
		id: NodeId;
		node: DocumentNode;
	}

	let { id, node }: Props = $props();

	const { editor } = getStudioSession();

	const ALT_MAX_LENGTH = 1000;

	const alt = $derived(typeof node.alt === 'string' ? node.alt : '');
</script>

<PanelSection
	title="Accessibility"
	note={alt === ''
		? 'Decorative. Screen readers and the reading flow skip this drawing until it has a description.'
		: 'Described. The drawing is part of the reading order.'}
>
	<TextField
		label="Alternative text"
		value={alt}
		multiline
		maxlength={ALT_MAX_LENGTH}
		placeholder="Describe what the drawing shows"
		oncommit={(value: string) => setPathAlt(editor, id, value.trim())}
	/>
</PanelSection>
