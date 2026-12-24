<?php

declare(strict_types=1);

final class SimpleXmlSubclass extends SimpleXMLElement
{
    public function label(): string
    {
        return (string) $this['label'];
    }
}

function simplexml_subclass_xpath(SimpleXmlSubclass $xml): string
{
    $found = $xml->xpath('//item');
    if ($found === false || $found === null || $found === []) {
        return '';
    }

    return $found[0]->label();
}

function simplexml_subclass_children(SimpleXmlSubclass $xml): string
{
    return $xml->getChildren()?->label() ?? '';
}
