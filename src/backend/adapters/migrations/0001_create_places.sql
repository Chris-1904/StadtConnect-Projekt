CREATE TABLE places (
    id                  text PRIMARY KEY CHECK (btrim(id) <> ''),
    name                text NOT NULL CHECK (btrim(name) <> ''),
    categories          text[] NOT NULL CHECK (
        cardinality(categories) > 0
        AND array_position(categories, NULL) IS NULL
        AND array_position(categories, '') IS NULL
    ),
    district            text NOT NULL CHECK (btrim(district) <> ''),
    subdistrict         text NOT NULL CHECK (btrim(subdistrict) <> ''),
    lat                 double precision NOT NULL CHECK (lat BETWEEN -90 AND 90),
    lon                 double precision NOT NULL CHECK (lon BETWEEN -180 AND 180),
    geometry            jsonb NOT NULL CHECK (
        jsonb_typeof(geometry) = 'object'
        AND (geometry->>'type' IN ('Point', 'Polygon', 'MultiPolygon')) IS TRUE
        AND jsonb_typeof(geometry->'coordinates') IS NOT DISTINCT FROM 'array'
    ),
    source_kind         text NOT NULL CHECK (btrim(source_kind) <> ''),
    source_label        text NOT NULL CHECK (btrim(source_label) <> ''),
    source_url          text NOT NULL CHECK (btrim(source_url) <> ''),
    source_feature_id   text CHECK (btrim(source_feature_id) <> ''),
    source_retrieved_at timestamptz NOT NULL CHECK (isfinite(source_retrieved_at)),
    real                boolean NOT NULL CHECK (real),
    details             jsonb NOT NULL CHECK (
        jsonb_typeof(details) = 'object'
        AND NOT (details ?| ARRAY[
            'id', 'name', 'categories', 'district', 'subdistrict', 'lat', 'lon',
            'geometry', 'sourceKind', 'sourceLabel', 'sourceUrl', 'sourceFeatureId',
            'sourceRetrievedAt', 'real'
        ])
        AND jsonb_typeof(details->'address') IS NOT DISTINCT FROM 'string'
        AND jsonb_typeof(details->'access') IS NOT DISTINCT FROM 'string'
        AND jsonb_typeof(details->'accessConfirmed') IS NOT DISTINCT FROM 'boolean'
        AND jsonb_typeof(details->'website') IS NOT DISTINCT FROM 'string'
        AND jsonb_typeof(details->'positionMethod') IS NOT DISTINCT FROM 'string'
        AND jsonb_typeof(details->'info') IS NOT DISTINCT FROM 'object'
    )
);
