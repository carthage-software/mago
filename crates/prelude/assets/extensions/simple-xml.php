<?php

#[AllowDynamicProperties]
class SimpleXMLElement implements Traversable, ArrayAccess, Countable, Iterator, Stringable, RecursiveIterator
{
    /**
     * @throws Exception
     */
    public function __construct(
        string $data,
        int $options = 0,
        bool $dataIsURL = false,
        string $namespaceOrPrefix = '',
        bool $isPrefix = false,
    ) {}

    /**
     * @return static|null
     *
     * @ignore-nullable-return
     */
    public function __get(string $name): ?static {}

    public function __set(string $name, string|int|float|bool|null|SimpleXMLElement $value): void {}

    public function __isset(string $name): bool {}

    public function __unset(string $name): void {}

    public function asXML(?string $filename = null): string|bool {}

    public function saveXML(?string $filename = null): string|bool {}

    /**
     * @return list<static>|false|null
     */
    public function xpath(string $expression): array|false|null {}

    public function registerXPathNamespace(string $prefix, string $namespace): bool {}

    public function attributes(?string $namespaceOrPrefix = null, bool $isPrefix = false): ?static {}

    public function children(?string $namespaceOrPrefix = null, bool $isPrefix = false): ?static {}

    /**
     * @return array<string, string>
     */
    public function getNamespaces(bool $recursive = false): array {}

    /**
     * @return array<string, string>|false
     */
    public function getDocNamespaces(bool $recursive = false, bool $fromRoot = true): array|false {}

    public function getName(): string {}

    public function addChild(string $qualifiedName, ?string $value = null, ?string $namespace = null): ?static {}

    public function addAttribute(string $qualifiedName, string $value, ?string $namespace = null): void {}

    public function __toString(): string {}

    #[Mago\AvailableSince(80300)]
    public function __debugInfo(): ?array {}

    /**
     * @return int<0, max>
     */
    public function count(): int {}

    /**
     * @param string|int $offset
     *
     * @return bool
     */
    public function offsetExists($offset) {}

    /**
     * @param string|int $offset
     *
     * @return static|null
     */
    public function offsetGet($offset) {}

    /**
     * @param string|int $offset
     *
     * @param mixed $value
     */
    public function offsetSet($offset, $value) {}

    /**
     * @param string|int $offset
     *
     * @return void
     */
    public function offsetUnset($offset) {}

    public function rewind(): void {}

    public function valid(): bool {}

    public function current(): static {}

    public function key(): string {}

    public function next(): void {}

    public function hasChildren(): bool {}

    /**
     * @return static|null
     */
    public function getChildren(): ?SimpleXMLElement {}
}

class SimpleXMLIterator extends SimpleXMLElement implements RecursiveIterator, Countable, Stringable
{
    /**
     * @return void
     */
    public function rewind() {}

    /**
     * @return bool
     */
    public function valid() {}

    /**
     * @return static|null
     */
    public function current() {}

    /**
     * @return string|false
     */
    public function key() {}

    /**
     * @return void
     */
    public function next() {}

    /**
     * @return bool
     */
    public function hasChildren() {}

    /**
     * @return SimpleXMLIterator
     */
    public function getChildren() {}

    /**
     * @return string
     */
    public function __toString() {}

    public function count() {}
}

/**
 * @template T of SimpleXMLElement
 *
 * @param class-string<T>|null $class_name
 *
 * @return T|false
 */
function simplexml_load_file(
    string $filename,
    ?string $class_name = SimpleXMLElement::class,
    int $options = 0,
    string $namespace_or_prefix = '',
    bool $is_prefix = false,
): SimpleXMLElement|false {}

/**
 * @template T of SimpleXMLElement
 *
 * @param class-string<T>|null $class_name
 *
 * @return T|false
 */
function simplexml_load_string(
    string $data,
    ?string $class_name = SimpleXMLElement::class,
    int $options = 0,
    string $namespace_or_prefix = '',
    bool $is_prefix = false,
): SimpleXMLElement|false {}

/**
 * @template T of SimpleXMLElement
 *
 * @param class-string<T>|null $class_name
 *
 * @return T|null
 */
function simplexml_import_dom(object $node, ?string $class_name = SimpleXMLElement::class): ?SimpleXMLElement {}
