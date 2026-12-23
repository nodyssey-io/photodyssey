// The only place where numbers, durations and sizes are formatted.

export interface NumberFormatter {
  integer: (value: number) => string;
  /** An exposure time in seconds, such as "1/125 s" or "2.5 s". */
  exposureTime: (seconds: number) => string;
  aperture: (value: number) => string;
  sensitivity: (value: number) => string;
  focalLength: (millimetres: number) => string;
  /** The length of a video, such as "1:05" or "1:02:03". */
  duration: (seconds: number) => string;
  fileSize: (bytes: number) => string;
  dimensions: (width: number, height: number) => string;
  /** An angle in degrees without its sign: the caller adds the hemisphere. */
  degrees: (value: number) => string;
  /** The offset of a local time from UTC, such as "UTC+02:00". */
  utcOffset: (minutes: number) => string;
}

const SIZE_UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte'] as const;

export function createNumberFormatter(locale: string): NumberFormatter {
  const format = (options: Intl.NumberFormatOptions) => new Intl.NumberFormat(locale, options);
  const whole = format({ maximumFractionDigits: 0 });
  const tenths = format({ maximumFractionDigits: 1 });
  const twoDigits = format({ minimumIntegerDigits: 2, useGrouping: false });
  const coordinate = format({ minimumFractionDigits: 5, maximumFractionDigits: 5 });
  const seconds = format({
    style: 'unit',
    unit: 'second',
    unitDisplay: 'narrow',
    maximumFractionDigits: 1,
  });
  const millimetres = format({
    style: 'unit',
    unit: 'millimeter',
    unitDisplay: 'short',
    maximumFractionDigits: 1,
  });

  return {
    integer: (value) => whole.format(value),
    exposureTime: (value) => {
      // Cameras write short exposures as fractions of a second.
      if (value > 0 && value < 0.3) return `1/${whole.format(Math.round(1 / value))}\u00a0s`;
      return seconds.format(value).replace(/\s?s$/, '\u00a0s');
    },
    aperture: (value) => `f/${tenths.format(value)}`,
    sensitivity: (value) => `ISO\u00a0${format({ useGrouping: false }).format(value)}`,
    focalLength: (value) => millimetres.format(value),
    duration: (value) => {
      const total = Math.max(0, Math.round(value));
      const hours = Math.floor(total / 3600);
      const minutes = Math.floor((total % 3600) / 60);
      const rest = twoDigits.format(total % 60);
      return hours > 0
        ? `${whole.format(hours)}:${twoDigits.format(minutes)}:${rest}`
        : `${whole.format(minutes)}:${rest}`;
    },
    fileSize: (bytes) => {
      let value = bytes;
      let unit = 0;
      while (value >= 1000 && unit < SIZE_UNITS.length - 1) {
        value /= 1000;
        unit += 1;
      }
      return format({
        style: 'unit',
        unit: SIZE_UNITS[unit] ?? 'byte',
        unitDisplay: unit === 0 ? 'long' : 'short',
        maximumFractionDigits: value < 10 ? 1 : 0,
      }).format(value);
    },
    // Without grouping: digits of dimensions are conventionally written together.
    dimensions: (width, height) => {
      const pixels = format({ useGrouping: false });
      return `${pixels.format(width)}\u00a0×\u00a0${pixels.format(height)}`;
    },
    degrees: (value) => `${coordinate.format(Math.abs(value))}°`,
    utcOffset: (minutes) => {
      const absolute = Math.abs(minutes);
      const sign = minutes < 0 ? '−' : '+';
      return `UTC${sign}${twoDigits.format(Math.floor(absolute / 60))}:${twoDigits.format(absolute % 60)}`;
    },
  };
}
