export interface CurrentWeather {
  temperature: number
  weatherCode: number
  windSpeed: number | null
  humidity: number | null
  precipitation: number | null
}

export interface DailyForecast {
  date: string
  weatherCode: number
  max: number
  min: number
  precipitationProbability: number | null
}

export interface WeatherBundle {
  city: string
  current: CurrentWeather
  daily: DailyForecast[]
  airQuality: { europeanAqi: number | null; pm25: number | null } | null
}

const WEATHER_TEXT: Record<number, string> = {
  0: '晴',
  1: '大致晴朗',
  2: '多云',
  3: '阴',
  45: '雾',
  48: '雾凇',
  51: '小毛雨',
  53: '毛雨',
  55: '大毛雨',
  56: '冻毛雨',
  57: '强冻毛雨',
  61: '小雨',
  63: '中雨',
  65: '大雨',
  66: '冻雨',
  67: '强冻雨',
  71: '小雪',
  73: '中雪',
  75: '大雪',
  77: '雪粒',
  80: '小阵雨',
  81: '中阵雨',
  82: '大阵雨',
  85: '小阵雪',
  86: '大阵雪',
  95: '雷阵雨',
  96: '雷阵雨伴冰雹',
  99: '强雷阵雨伴冰雹',
}

export function weatherText(code: number): string {
  return WEATHER_TEXT[code] ?? '未知'
}

/** 图标与天气代码共用一套映射，日历和天气面板保持一致。 */
export function weatherIcon(code: number): string {
  if (code === 0) return 'sun'
  if (code === 1 || code === 2) return 'weather'
  if (code === 3) return 'cloud'
  if (code === 45 || code === 48) return 'fog'
  if ((code >= 51 && code <= 67) || (code >= 80 && code <= 82)) return 'rain'
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return 'snow'
  if (code >= 95) return 'storm'
  return 'cloud'
}

/**
 * 通过 Open-Meteo 获取天气（免费、无需 API Key）：
 * 地理编码 + 当前天气 + 未来 6 天预报
 */
export interface WeatherLocation { name: string; latitude: number; longitude: number; admin1?: string; country?: string }
export async function searchCities(city: string): Promise<WeatherLocation[]> {
  const geoUrl =
    'https://geocoding-api.open-meteo.com/v1/search?name=' +
    encodeURIComponent(city) +
    '&count=10&language=zh&format=json'
  const geoRes = await fetch(geoUrl)
  if (!geoRes.ok) throw new Error('城市查询失败，请稍后重试')
  const geo = (await geoRes.json()) as {
    results?: WeatherLocation[]
  }
  return geo.results ?? []
}
function finite(value: number | null | undefined): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null
}

export async function fetchWeather(city: string, selected?: WeatherLocation | null): Promise<WeatherBundle> {
  const loc = selected ?? (await searchCities(city))[0]
  if (!loc) throw new Error(`未找到城市「${city}」`)

  const url =
    `https://api.open-meteo.com/v1/forecast?latitude=${loc.latitude}&longitude=${loc.longitude}` +
    '&current=temperature_2m,weather_code,wind_speed_10m,relative_humidity_2m,precipitation&wind_speed_unit=ms' +
    '&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max' +
    '&forecast_days=8&timezone=auto'
  const airUrl = `https://air-quality-api.open-meteo.com/v1/air-quality?latitude=${loc.latitude}&longitude=${loc.longitude}&current=european_aqi,pm2_5&timezone=auto`
  // 空气质量服务独立失败时，天气预报仍然可用。
  const airRequest = fetch(airUrl, { signal: AbortSignal.timeout(8000) }).then(async res => {
    if (!res.ok) return null
    const air = await res.json() as { current?: { european_aqi?: number | null; pm2_5?: number | null } }
    return { europeanAqi: finite(air.current?.european_aqi), pm25: finite(air.current?.pm2_5) }
  }).catch(() => null)
  const res = await fetch(url)
  if (!res.ok) throw new Error('天气请求失败，请稍后重试')
  const d = (await res.json()) as {
    current: { temperature_2m: number; weather_code: number; wind_speed_10m?: number | null; relative_humidity_2m?: number | null; precipitation?: number | null }
    daily: {
      time: string[]
      weather_code: number[]
      temperature_2m_max: number[]
      temperature_2m_min: number[]
      precipitation_probability_max?: (number | null)[]
    }
  }

  const daily: DailyForecast[] = d.daily.time.map((t, i) => ({
    date: t,
    weatherCode: d.daily.weather_code[i]!,
    max: Math.round(d.daily.temperature_2m_max[i]!),
    min: Math.round(d.daily.temperature_2m_min[i]!),
    precipitationProbability: finite(d.daily.precipitation_probability_max?.[i]),
  }))

  return {
    city: loc.name,
    current: {
      temperature: Math.round(d.current.temperature_2m),
      weatherCode: d.current.weather_code,
      windSpeed: finite(d.current.wind_speed_10m),
      humidity: finite(d.current.relative_humidity_2m),
      precipitation: finite(d.current.precipitation),
    },
    daily,
    airQuality: await airRequest,
  }
}

export interface SunTimesBundle {
  city: string
  /** 当天日期 YYYY-MM-DD */
  date: string
  /** HH:MM */
  sunrise: string
  /** HH:MM */
  sunset: string
  /** 白昼时长（秒） */
  daylightSec: number
}

/** 日出日落（与天气共用 Open-Meteo 与城市配置，请求体很小） */
export async function fetchSunTimes(city: string, selected?: WeatherLocation | null): Promise<SunTimesBundle> {
  const loc = selected ?? (await searchCities(city))[0]
  if (!loc) throw new Error(`未找到城市「${city}」`)
  const url =
    `https://api.open-meteo.com/v1/forecast?latitude=${loc.latitude}&longitude=${loc.longitude}` +
    '&daily=sunrise,sunset,daylight_duration&forecast_days=1&timezone=auto'
  const res = await fetch(url, { signal: AbortSignal.timeout(8000) })
  if (!res.ok) throw new Error('日出日落请求失败，请稍后重试')
  const d = (await res.json()) as { daily: { time: string[]; sunrise: string[]; sunset: string[]; daylight_duration: number[] } }
  const short = (value: string | undefined) => (value?.includes('T') ? value.slice(11, 16) : value ?? '--:--')
  return {
    city: loc.name,
    date: d.daily.time[0] ?? '',
    sunrise: short(d.daily.sunrise[0]),
    sunset: short(d.daily.sunset[0]),
    daylightSec: d.daily.daylight_duration[0] ?? 0,
  }
}
