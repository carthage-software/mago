<?php

/**
 * @template T of Countable
 *
 * @param T&SimpleXMLElement $value
 */
function xml_count(mixed $value): int
{
    if (!$value) {
        return 0;
    }

    return count($value);
}

/**
 * @template T of object
 *
 * @param T&SimpleXMLIterator $value
 */
function empty_iterator(mixed $value): bool
{
    return empty($value);
}

/**
 * @template T of non-empty-mixed
 *
 * @param T&SimpleXMLElement $value
 *
 * @return true
 */
function truthy_xml(mixed $value): bool
{
    return (bool) $value;
}
