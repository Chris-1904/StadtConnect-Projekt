INSERT INTO places (
    id, name, categories, district, subdistrict, lat, lon, geometry,
    source_kind, source_label, source_url, source_feature_id, source_retrieved_at,
    real, details
)
SELECT
    p.id, p.name, p.categories, p.district, p.subdistrict, p.lat, p.lon, p.geometry,
    p."sourceKind", p."sourceLabel", p."sourceUrl", p."sourceFeatureId", p."sourceRetrievedAt",
    p.real, item - ARRAY[
        'id', 'name', 'categories', 'district', 'subdistrict', 'lat', 'lon',
        'geometry', 'sourceKind', 'sourceLabel', 'sourceUrl', 'sourceFeatureId',
        'sourceRetrievedAt', 'real'
    ]
FROM jsonb_array_elements(($1::text::jsonb)->'items') AS catalog(item)
CROSS JOIN LATERAL jsonb_to_record(item) AS p(
    id text, name text, categories text[], district text, subdistrict text,
    lat double precision, lon double precision, geometry jsonb,
    "sourceKind" text, "sourceLabel" text, "sourceUrl" text, "sourceFeatureId" text,
    "sourceRetrievedAt" timestamptz, real boolean
)
ORDER BY p.id COLLATE "C"
ON CONFLICT (id) DO NOTHING;
