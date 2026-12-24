<?php

declare(strict_types=1);

use MongoDB\BSON\Document;
use MongoDB\BSON\ObjectId;
use MongoDB\BSON\PackedArray;
use MongoDB\Driver\WriteResult;

function mongodb_write_concern_error_message(WriteResult $result): string
{
    if ($result->getWriteConcernError() === null) {
        return '';
    }

    return $result->getWriteConcernError()->getMessage();
}

/**
 * @return positive-int
 */
function mongodb_object_id_timestamp(ObjectId $id): int
{
    if ($id->getTimestamp() > 0) {
        return $id->getTimestamp();
    }

    return 1;
}

/**
 * @param Document<string> $document
 *
 * @throws MongoDB\Driver\Exception\RuntimeException
 */
function mongodb_document_values(Document $document): string
{
    return $document->get('first') . $document['last'];
}

/**
 * @param PackedArray<int> $array
 *
 * @return list<int>
 */
function mongodb_packed_array_values(PackedArray $array): array
{
    $values = [];
    foreach ($array as $index => $value) {
        $values[] = $index + $value;
    }

    return $values;
}

/**
 * @param Document<non-empty-string> $document
 *
 * @return non-empty-string
 *
 * @throws MongoDB\Driver\Exception\UnexpectedValueException
 * @throws MongoDB\Driver\Exception\LogicException
 */
function mongodb_document_iterator(Document $document): string
{
    $iterator = $document->getIterator();

    return $iterator->key() . $iterator->current();
}

/**
 * @param Document<int> $document
 *
 * @return Document<int|string>
 */
function mongodb_document_is_covariant(Document $document): Document
{
    return $document;
}
