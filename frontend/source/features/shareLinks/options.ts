import { defineMessages, type MessageDescriptor } from 'react-intl';
import type { ShareOptions } from '../../generated';

export const DEFAULT_OPTIONS: ShareOptions = {
  includeCaptions: true,
  includeCaptureDate: true,
  includeCameraMetadata: false,
  includeLocation: false,
  allowOriginalDownload: false,
};

export const OPTION_KEYS = Object.keys(DEFAULT_OPTIONS) as (keyof ShareOptions)[];

export const optionLabels: Record<keyof ShareOptions, MessageDescriptor> = defineMessages({
  includeCaptions: { id: 'sharing.option.captions' },
  includeCaptureDate: { id: 'sharing.option.captureDate' },
  includeCameraMetadata: { id: 'sharing.option.camera' },
  includeLocation: { id: 'sharing.option.location' },
  allowOriginalDownload: { id: 'sharing.option.originals' },
});

export const optionNames: Record<keyof ShareOptions, MessageDescriptor> = defineMessages({
  includeCaptions: { id: 'sharing.shows.captions' },
  includeCaptureDate: { id: 'sharing.shows.captureDate' },
  includeCameraMetadata: { id: 'sharing.shows.camera' },
  includeLocation: { id: 'sharing.shows.location' },
  allowOriginalDownload: { id: 'sharing.shows.originals' },
});
