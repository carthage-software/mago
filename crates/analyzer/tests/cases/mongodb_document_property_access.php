<?php

declare(strict_types=1);

use MongoDB\BSON\Document;

/**
 * @param Document<string> $document
 *
 * @throws MongoDB\Driver\Exception\RuntimeException
 */
function mongodb_document_property(Document $document): string
{
    return $document->name;
}

/**
 * @param Document<string> $document
 */
function mongodb_document_property_after_isset(Document $document): string
{
    if (isset($document->name)) {
        return $document->name;
    }

    return '';
}

function mongodb_document_property_is_mixed(Document $document): mixed
{
    /** @mago-expect analysis:non-documented-property */
    return $document->name ?? null;
}
