<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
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
	title={m.studio_inspector_accessibility()}
	note={alt === '' ? m.studio_path_note_decorative() : m.studio_path_note_described()}
>
	<TextField
		label={m.studio_inspector_alt_text()}
		value={alt}
		multiline
		maxlength={ALT_MAX_LENGTH}
		placeholder={m.studio_path_placeholder()}
		oncommit={(value: string) => setPathAlt(editor, id, value.trim())}
	/>
</PanelSection>
