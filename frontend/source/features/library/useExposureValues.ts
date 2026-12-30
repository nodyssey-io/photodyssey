import { useLocalization } from '../../localization/context';
import type { Facts } from './MediaFacts';

type Exposure = Pick<
  Facts,
  'exposureTimeSeconds' | 'aperture' | 'sensitivity' | 'focalLengthMillimetres'
>;

/** The known settings of the shot, formatted; none without a photo. */
export function useExposureValues(item: Exposure | undefined): string[] {
  const { numbers } = useLocalization();
  if (!item) return [];
  return [
    item.exposureTimeSeconds === null ? null : numbers.exposureTime(item.exposureTimeSeconds),
    item.aperture === null ? null : numbers.aperture(item.aperture),
    item.sensitivity === null ? null : numbers.sensitivity(item.sensitivity),
    item.focalLengthMillimetres === null ? null : numbers.focalLength(item.focalLengthMillimetres),
  ].filter((value) => value !== null);
}
