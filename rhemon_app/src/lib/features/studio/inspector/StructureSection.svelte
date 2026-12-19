<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import PropertyList, { type Property } from '../ui/PropertyList.svelte';
	import { describeNodeStructure, type NodeStructure } from './structure.ts';

	interface Props {
		id: NodeId;
	}

	let { id }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const structure = $derived(describeNodeStructure(editor.document, editor.tree, id));

	function describeLevel(level: number): string {
		return level === 1 ? 'H1 · Article title' : `H${level} · From section depth`;
	}

	function listProperties(details: NodeStructure): Property[] {
		const properties: Property[] = [];
		if (details.headingLevel !== undefined) {
			properties.push({ label: 'Level', value: describeLevel(details.headingLevel) });
		} else {
			properties.push({
				label: 'Section',
				value: details.sectionTitle || 'Top level',
				muted: details.sectionTitle === undefined
			});
		}
		properties.push({ label: 'Depth', value: String(details.sectionDepth) });
		properties.push({
			label: 'Reading order',
			value:
				details.readingPosition === undefined
					? 'Not read'
					: `${details.readingPosition} of ${details.readingCount}`
		});
		return properties;
	}
</script>

<PanelSection title="Structure">
	<PropertyList properties={listProperties(structure)} />
</PanelSection>
