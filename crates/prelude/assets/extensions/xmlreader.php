<?php

class XMLReader
{
    public const int NONE = 0;
    public const int ELEMENT = 1;
    public const int ATTRIBUTE = 2;
    public const int TEXT = 3;
    public const int CDATA = 4;
    public const int ENTITY_REF = 5;
    public const int ENTITY = 6;
    public const int PI = 7;
    public const int COMMENT = 8;
    public const int DOC = 9;
    public const int DOC_TYPE = 10;
    public const int DOC_FRAGMENT = 11;
    public const int NOTATION = 12;
    public const int WHITESPACE = 13;
    public const int SIGNIFICANT_WHITESPACE = 14;
    public const int END_ELEMENT = 15;
    public const int END_ENTITY = 16;
    public const int XML_DECLARATION = 17;
    public const int LOADDTD = 1;
    public const int DEFAULTATTRS = 2;
    public const int VALIDATE = 3;
    public const int SUBST_ENTITIES = 4;

    public int $attributeCount;

    public string $baseURI;

    public int $depth;

    public bool $hasAttributes;

    public bool $hasValue;

    public bool $isDefault;

    public bool $isEmptyElement;

    public string $localName;

    public string $name;

    public string $namespaceURI;

    public int $nodeType;

    public string $prefix;

    public string $value;

    public string $xmlLang;

    public function close(): true {}

    public function getAttribute(string $name): ?string {}

    public function getAttributeNo(int $index): ?string {}

    public function getAttributeNs(string $name, string $namespace): ?string {}

    public function getParserProperty(int $property): bool {}

    public function isValid(): bool {}

    public function lookupNamespace(string $prefix): ?string {}

    public function moveToAttribute(string $name): bool {}

    public function moveToAttributeNo(int $index): bool {}

    public function moveToAttributeNs(string $name, string $namespace): bool {}

    public function moveToElement(): bool {}

    public function moveToFirstAttribute(): bool {}

    public function moveToNextAttribute(): bool {}

    public function read(): bool {}

    public function next(?string $name = null): bool {}

    /** @return bool|XMLReader */
    public static function open(string $uri, ?string $encoding = null, int $flags = 0) {}

    #[Mago\AvailableSince(80400)]
    public static function fromUri(string $uri, ?string $encoding = null, int $flags = 0): static {}

    /** @param resource $stream */
    #[Mago\AvailableSince(80400)]
    public static function fromStream(
        $stream,
        ?string $encoding = null,
        int $flags = 0,
        ?string $documentUri = null,
    ): static {}

    public function readInnerXml(): string {}

    public function readOuterXml(): string {}

    public function readString(): string {}

    public function setSchema(?string $filename): bool {}

    public function setParserProperty(int $property, bool $value): bool {}

    public function setRelaxNGSchema(?string $filename): bool {}

    public function setRelaxNGSchemaSource(?string $source): bool {}

    /** @return bool|XMLReader */
    public static function XML(string $source, ?string $encoding = null, int $flags = 0) {}

    #[Mago\AvailableSince(80400)]
    public static function fromString(string $source, ?string $encoding = null, int $flags = 0): static {}

    public function expand(?DOMNode $baseNode = null): DOMNode|false {}
}
