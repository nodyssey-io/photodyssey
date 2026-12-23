// "12 photos", or "11 photos and 1 video" where videos are among them.

import { useIntl } from 'react-intl';
import { useLocalization } from './context';

export function useItemCount(): (itemCount: number, videoCount: number) => string {
  const intl = useIntl();
  const { numbers } = useLocalization();
  return (itemCount, videoCount) => {
    const counted = (count: number) => ({ count, formattedCount: numbers.integer(count) });
    const photoCount = itemCount - videoCount;
    const photos = intl.formatMessage({ id: 'view.photos' }, counted(photoCount));
    if (videoCount === 0) return photos;
    const videos = intl.formatMessage({ id: 'view.videos' }, counted(videoCount));
    if (photoCount === 0) return videos;
    return intl.formatMessage({ id: 'view.photosAndVideos' }, { photos, videos });
  };
}
