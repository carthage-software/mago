<?php

declare(strict_types=1);

function name_of(SimpleXMLElement $xml): string
{
    return (string) $xml;
}

function read_a_child_of_a_missing_element(SimpleXMLElement $xml): string
{
    if ($xml->item->name === null) {
        return 'none';
    }

    \Mago\confirm($xml->item->name, 'SimpleXMLElement');

    return name_of($xml->item->name) . name_of($xml->item) . name_of($xml->title->short ?? $xml);
}

function read_each_child(SimpleXMLElement $xml): string
{
    $names = '';
    foreach ($xml->item as $item) {
        $names .= name_of($item->name);
    }

    return $names;
}
