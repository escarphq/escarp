<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { acceptsBackgroundColor } from '#lib/features/documents/node-style.ts';
	import type {
		Background,
		BackgroundImage,
		Gradient,
		NodeId
	} from '#lib/features/documents/types.ts';
	import type { LibraryMedia } from '#lib/features/media/library-api.ts';
	import PaintFields from '../inspector/PaintFields.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import BackgroundImageEditor from './BackgroundImageEditor.svelte';
	import { DEFAULT_GRADIENT } from './gradient-edit.ts';
	import GradientEditor from './GradientEditor.svelte';
	import MixedNotice from './MixedNotice.svelte';
	import {
		CLEARED_BACKGROUND,
		patchBackground,
		patchBackgroundImage,
		readStyle,
		replaceBackgroundMedia,
		shareValue
	} from './style-edit.ts';
	import StyleProperty from './StyleProperty.svelte';
	import StyleSection from './StyleSection.svelte';
	import { createStyleWriter } from './style-writer.ts';
	import { DEFAULT_HIGHLIGHT } from './default-colors.ts';

	interface Props {
		ids: readonly NodeId[];
		title?: string;
	}

	const INITIAL_COLOR = DEFAULT_HIGHLIGHT;

	let { ids, title = m.studio_style_background() }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;
	const writer = createStyleWriter(editor, () => ids);

	const nodes = $derived(ids.map((id) => editor.document.nodes[id]));
	const backgrounds = $derived(nodes.map((node) => readStyle(node).background));
	const colorable = $derived(nodes.every(acceptsBackgroundColor));
	const colors = $derived(
		new Map(ids.map((id, index) => [id, backgrounds[index]?.color] as const))
	);
	const gradients = $derived(backgrounds.map((background) => background?.gradient));
	const gradient = $derived(shareValue(gradients).value);
	const images = $derived(backgrounds.map((background) => background?.image));
	const image = $derived(shareValue(images).value);

	function patch(fields: Partial<Background>) {
		return (current: Background | undefined) => patchBackground(current, fields);
	}

	function patchImage(fields: Partial<BackgroundImage>) {
		return (current: Background | undefined) =>
			current?.image
				? patchBackground(current, { image: patchBackgroundImage(current.image, fields) })
				: current;
	}

	function applyColors(paints: ReadonlyMap<NodeId, string>) {
		return (current: Background | undefined, id: NodeId) =>
			patchBackground(current, { color: paints.get(id) });
	}

	function commit(fields: Partial<Background>, field?: string) {
		writer.commit('background', patch(fields), field);
	}

	function chooseImage() {
		const targets = ids;
		session.openMediaLibrary({
			purpose: m.studio_background_choose(),
			apply: ({ id }: LibraryMedia) =>
				createStyleWriter(editor, () => targets).commit('background', (current) =>
					replaceBackgroundMedia(current, id)
				)
		});
	}
</script>

<StyleSection
	{title}
	modified={backgrounds.some((background) => background !== undefined)}
	onreset={() => commit(CLEARED_BACKGROUND)}
>
	{#if colorable}
		<StyleProperty
			title={m.studio_background_color()}
			present={backgrounds.some((background) => background?.color !== undefined)}
			onadd={() => commit({ color: INITIAL_COLOR })}
			onremove={() => commit({ color: undefined })}
		>
			<PaintFields
				label={m.studio_background_color()}
				paints={colors}
				initial={INITIAL_COLOR}
				onpreview={(paints: Map<NodeId, string>) =>
					writer.preview('background', applyColors(paints))}
				oncancel={() => writer.cancel()}
				oncommit={(paints: Map<NodeId, string>) =>
					writer.commit('background', applyColors(paints), 'color')}
			/>
		</StyleProperty>
	{/if}
	<StyleProperty
		title={m.studio_background_gradient()}
		present={gradients.some((value) => value !== undefined)}
		onadd={() => commit({ gradient: DEFAULT_GRADIENT })}
		onremove={() => commit({ gradient: undefined })}
	>
		{#if gradient}
			<GradientEditor
				{gradient}
				onpreview={(value: Gradient) => writer.preview('background', patch({ gradient: value }))}
				oncancel={() => writer.cancel()}
				oncommit={(value: Gradient, field?: string) =>
					commit({ gradient: value }, field && `gradient-${field}`)}
			/>
		{:else}
			<MixedNotice onunify={() => commit({ gradient: gradients.find(Boolean) })} />
		{/if}
	</StyleProperty>
	<StyleProperty
		title={m.studio_background_image()}
		present={images.some((value) => value !== undefined)}
		onadd={chooseImage}
		onremove={() => commit({ image: undefined })}
	>
		{#if image}
			<BackgroundImageEditor
				{image}
				onchoose={chooseImage}
				onpreview={(fields: Partial<BackgroundImage>) =>
					writer.preview('background', patchImage(fields))}
				oncancel={() => writer.cancel()}
				oncommit={(fields: Partial<BackgroundImage>, field?: string) =>
					writer.commit('background', patchImage(fields), field)}
			/>
		{:else}
			<MixedNotice onunify={() => commit({ image: images.find(Boolean) })} />
		{/if}
	</StyleProperty>
</StyleSection>
