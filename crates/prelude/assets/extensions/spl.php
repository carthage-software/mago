<?php

class LogicException extends Exception {}

class BadFunctionCallException extends LogicException {}

class BadMethodCallException extends BadFunctionCallException {}

class DomainException extends LogicException {}

class InvalidArgumentException extends LogicException {}

class LengthException extends LogicException {}

class OutOfRangeException extends LogicException {}

class RuntimeException extends Exception {}

class OutOfBoundsException extends RuntimeException {}

class OverflowException extends RuntimeException {}

class RangeException extends RuntimeException {}

class UnderflowException extends RuntimeException {}

class UnexpectedValueException extends RuntimeException {}

/**
 * @template-implements Iterator<never, never>
 */
class EmptyIterator implements Iterator
{
    /**
     * @return never
     */
    public function current() {}

    /**
     * @return never
     */
    public function key() {}

    /**
     * @return void
     */
    public function next() {}

    /**
     * @return void
     */
    public function rewind() {}

    /**
     * @return false
     */
    public function valid() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as Iterator<K, V> = Iterator<K, V>
 *
 * @template-implements OuterIterator<K, V>
 *
 * @template-extends FilterIterator<K, V, TIterator>
 */
class CallbackFilterIterator extends FilterIterator implements OuterIterator
{
    /**
     * @param TIterator $iterator
     * @param (callable(V, K, TIterator): mixed) $callback
     */
    public function __construct(Iterator $iterator, callable $callback) {}

    public function accept(): bool {}

    /**
     * @return V|null
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as RecursiveIterator<K, V> = RecursiveIterator<K, V>
 *
 * @template-implements RecursiveIterator<K, V>
 * @template-extends CallbackFilterIterator<K, V, TIterator>
 */
class RecursiveCallbackFilterIterator extends CallbackFilterIterator implements RecursiveIterator
{
    /**
     * @param TIterator $iterator
     * @param (callable(V, K, TIterator): mixed) $callback
     */
    public function __construct(RecursiveIterator $iterator, callable $callback) {}

    /**
     * @return RecursiveCallbackFilterIterator<K, V, TIterator>
     */
    public function getChildren() {}

    /**
     * @return bool
     */
    public function hasChildren() {}

    /**
     * @return V|null
     */
    public function current() {}

    /**
     * @return K|null
     */
    public function key() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 *
 * @template-extends Iterator<K, V>
 */
interface RecursiveIterator extends Iterator
{
    /**
     * @return bool
     */
    public function hasChildren();

    /**
     * @return RecursiveIterator<K, V>|null
     */
    public function getChildren();
}

/**
 * @template-covariant K
 * @template-covariant V
 *
 * @implements OuterIterator<K, V>
 */
class RecursiveIteratorIterator implements OuterIterator
{
    public const LEAVES_ONLY = 0;
    public const SELF_FIRST = 1;
    public const CHILD_FIRST = 2;
    public const CATCH_GET_CHILD = 16;

    /**
     * @param Traversable<K, V> $iterator
     */
    public function __construct(Traversable $iterator, int $mode = self::LEAVES_ONLY, int $flags = 0) {}

    public function rewind(): void {}

    public function valid(): bool {}

    /**
     * @return null|K
     */
    public function key(): mixed {}

    /**
     * @return null|V
     */
    public function current(): mixed {}

    public function next(): void {}

    public function getDepth(): int {}

    /**
     * @return RecursiveIterator<K, V>|null
     */
    public function getSubIterator(?int $level = null): ?RecursiveIterator {}

    /**
     * @return RecursiveIterator<K, V>
     */
    public function getInnerIterator(): RecursiveIterator {}

    public function beginIteration(): void {}

    public function endIteration(): void {}

    public function callHasChildren(): bool {}

    /**
     * @return RecursiveIterator<K, V>|null
     */
    public function callGetChildren(): ?RecursiveIterator {}

    public function beginChildren(): void {}

    public function endChildren(): void {}

    public function nextElement(): void {}

    public function setMaxDepth(int $maxDepth = -1): void {}

    public function getMaxDepth(): int|false {}
}

/**
 * @template-covariant K
 * @template-covariant V
 *
 * @template-extends Iterator<K, V>
 */
interface OuterIterator extends Iterator
{
    /**
     * @return Iterator<K, V>
     */
    public function getInnerIterator();
}

/**
 * @template K
 * @template-covariant V
 * @template I of Traversable<K, V> = Traversable<K, V>
 *
 * @implements OuterIterator<K, V>
 *
 * @mixin I
 */
class IteratorIterator implements OuterIterator
{
    /**
     * @param I $iterator
     * @param class-string|null $class
     */
    public function __construct(Traversable $iterator, ?string $class = null) {}

    /**
     * @return Iterator<K, V>|null
     */
    public function getInnerIterator(): ?Iterator {}

    /**
     * @return void
     */
    public function rewind(): void {}

    public function valid(): bool {}

    /**
     * @return null|K
     */
    public function key(): mixed {}

    /**
     * @return null|V
     */
    public function current(): mixed {}

    public function next(): void {}

    public function __call(string $name, array $argv): mixed {}
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as Traversable<K, V> = Traversable<K, V>
 *
 * @template-extends IteratorIterator<K, V, TIterator>
 */
abstract class FilterIterator extends IteratorIterator
{
    /** @return bool */
    abstract public function accept();

    /**
     * @param TIterator&Iterator<K, V> $iterator
     */
    public function __construct(Iterator $iterator) {}

    /**
     * @return null|V
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return null|K
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as RecursiveIterator<K, V> = RecursiveIterator<K, V>
 *
 * @template-extends FilterIterator<K, V, TIterator>
 * @template-implements RecursiveIterator<K, V>
 */
abstract class RecursiveFilterIterator extends FilterIterator implements RecursiveIterator
{
    /**
     * @param TIterator $iterator
     */
    public function __construct(RecursiveIterator $iterator) {}

    /**
     * @return static|null
     */
    public function getChildren() {}

    /**
     * @return bool
     */
    public function hasChildren() {}

    /**
     * @return V|null
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template K
 * @template V
 * @template TIterator as RecursiveIterator<K, V> = RecursiveIterator<K, V>
 *
 * @template-extends RecursiveFilterIterator<K, V, TIterator>
 */
class ParentIterator extends RecursiveFilterIterator implements RecursiveIterator, OuterIterator
{
    /**
     * @return bool
     */
    public function accept() {}

    /**
     * @param TIterator $iterator
     */
    public function __construct(RecursiveIterator $iterator) {}

    /**
     * @return ParentIterator<K, V>|null
     */
    public function getChildren() {}

    /**
     * @return bool
     */
    public function hasChildren() {}

    /**
     * @return void
     */
    public function next() {}

    /**
     * @return void
     */
    public function rewind() {}

    /**
     * @return V|null
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 *
 * @template-extends Iterator<K, V>
 */
interface SeekableIterator extends Iterator
{
    public function seek(int $offset): void;
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as Iterator<K, V> = Iterator<K, V>
 *
 * @template-implements OuterIterator<K, V>
 * @template-extends IteratorIterator<K, V, TIterator>
 */
class LimitIterator extends IteratorIterator implements OuterIterator
{
    /**
     * @param TIterator $iterator
     */
    public function __construct(Iterator $iterator, int $offset = 0, int $limit = -1) {}

    public function getPosition(): int {}

    public function seek(int $offset): int {}

    /**
     * @return V|null
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as Iterator<K, V> = Iterator<K, V>
 *
 * @template-implements OuterIterator<K, V>
 * @template-implements ArrayAccess<K, V>
 *
 * @template-extends IteratorIterator<K, V, TIterator>
 */
class CachingIterator extends IteratorIterator implements OuterIterator, ArrayAccess, Countable
{
    const CALL_TOSTRING = 1;
    const CATCH_GET_CHILD = 16;
    const TOSTRING_USE_KEY = 2;
    const TOSTRING_USE_CURRENT = 4;
    const TOSTRING_USE_INNER = 8;
    const FULL_CACHE = 256;

    /**
     * @param TIterator $iterator
     */
    public function __construct(Iterator $iterator, int $flags = self::CALL_TOSTRING) {}

    /** @return non-negative-int */
    public function count(): int {}

    /** @param K $key */
    public function offsetExists($key): bool {}

    /**
     * @param K $key
     *
     * @return V
     */
    public function offsetGet($key): mixed {}

    /**
     * @param K $key
     * @param V $value
     */
    public function offsetSet($key, mixed $value): void {}

    /** @param K $key */
    public function offsetUnset($key): void {}

    /**
     * @return bool
     */
    public function hasNext() {}

    public function __toString(): string {}

    public function getFlags(): int {}

    public function setFlags(int $flags): void {}

    /**
     * @return V|null
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     * @ignore-nullable-return
     */
    public function key() {}

    /**
     * @return array<array-key, V>
     */
    public function getCache() {}
}

/**
 * @template K
 * @template-covariant V
 * @template-covariant TIterator as Iterator<K, V> = Iterator<K, V>
 *
 * @template-implements RecursiveIterator<K, V>
 * @template-extends CachingIterator<K, V, TIterator>
 */
class RecursiveCachingIterator extends CachingIterator implements RecursiveIterator
{
    /**
     * @return RecursiveCachingIterator<K, V, TIterator>|null
     */
    public function getChildren() {}

    /**
     * @return bool
     */
    public function hasChildren() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as Iterator<K, V> = Iterator<K, V>
 *
 * @template-extends IteratorIterator<K, V, TIterator>
 */
class NoRewindIterator extends IteratorIterator
{
    /**
     * @param TIterator $iterator
     */
    public function __construct(Iterator $iterator) {}

    /**
     * @return V|null
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template K
 * @template V
 * @template TIterator as Iterator<K, V> = Iterator<K, V>
 *
 * @template-extends IteratorIterator<K, V, TIterator>
 */
class AppendIterator extends IteratorIterator
{
    public function __construct() {}

    /**
     * @param TIterator $iterator
     * @return void
     */
    public function append(Iterator $iterator) {}

    /**
     * @return ArrayIterator<K, V>
     */
    public function getArrayIterator() {}

    /**
     * @return int
     */
    public function getIteratorIndex() {}

    /**
     * @return V|null
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as Iterator<K, V> = Iterator<K, V>
 *
 * @template-extends IteratorIterator<K, V, TIterator>
 */
class InfiniteIterator extends IteratorIterator
{
    /**
     * @param TIterator $iterator
     */
    public function __construct(Iterator $iterator) {}

    /**
     * @return V|null
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as Iterator<K, V> = Iterator<K, V>
 *
 * @template-extends FilterIterator<K, V, TIterator>
 */
class RegexIterator extends FilterIterator
{
    public ?string $replacement = null;

    const INVERT_MATCH = 2;
    const MATCH = 0;
    const GET_MATCH = 1;
    const ALL_MATCHES = 2;
    const SPLIT = 3;
    const REPLACE = 4;
    const USE_KEY = 1;

    /**
     * @param TIterator $iterator
     * @param string $pattern
     * @param RegexIterator::MATCH|RegexIterator::GET_MATCH|RegexIterator::ALL_MATCHES|RegexIterator::SPLIT|RegexIterator::REPLACE $mode
     * @param int $flags
     */
    public function __construct(
        Iterator $iterator,
        string $pattern,
        int $mode = self::MATCH,
        int $flags = 0,
        int $pregFlags = 0,
    ) {}

    public function accept(): bool {}

    public function getMode(): int {}

    public function setMode(int $mode): void {}

    public function getFlags(): int {}

    public function setFlags(int $flags): void {}

    public function getRegex(): string {}

    public function getPregFlags(): int {}

    public function setPregFlags(int $pregFlags): void {}

    /**
     * @return null|V
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return null|K
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template-covariant K
 * @template-covariant V
 * @template-covariant TIterator as RecursiveIterator<K, V> = RecursiveIterator<K, V>
 *
 * @template-implements RecursiveIterator<K, V>
 * @template-extends RegexIterator<K, V, TIterator>
 */
class RecursiveRegexIterator extends RegexIterator implements RecursiveIterator
{
    const MATCH = 0;
    const GET_MATCH = 1;
    const ALL_MATCHES = 2;
    const SPLIT = 3;
    const REPLACE = 4;
    const USE_KEY = 1;

    /**
     * @param TIterator $iterator
     * @param string $pattern
     * @param RecursiveRegexIterator::MATCH|RecursiveRegexIterator::GET_MATCH|RecursiveRegexIterator::ALL_MATCHES|RecursiveRegexIterator::SPLIT|RecursiveRegexIterator::REPLACE $mode
     * @param int $flags
     * @param int $pregFlags
     */
    public function __construct(
        RecursiveIterator $iterator,
        string $pattern,
        int $mode = self::MATCH,
        int $flags = 0,
        int $pregFlags = 0,
    ) {}

    /**
     * @return RecursiveRegexIterator<K, V>
     */
    public function getChildren() {}

    public function hasChildren(): bool {}
}

/**
 * @template-covariant K
 * @template-covariant V
 *
 * @template-extends RecursiveIteratorIterator<K, V>
 * @template-implements OuterIterator<K, V>
 */
class RecursiveTreeIterator extends RecursiveIteratorIterator implements OuterIterator
{
    const LEAVES_ONLY = 0;
    const SELF_FIRST = 1;
    const CHILD_FIRST = 2;
    const CATCH_GET_CHILD = 16;

    const BYPASS_CURRENT = 4;
    const BYPASS_KEY = 8;
    const PREFIX_LEFT = 0;
    const PREFIX_MID_HAS_NEXT = 1;
    const PREFIX_MID_LAST = 2;
    const PREFIX_END_HAS_NEXT = 3;
    const PREFIX_END_LAST = 4;
    const PREFIX_RIGHT = 5;

    /**
     * @return void
     */
    public function beginChildren() {}

    /**
     * @return RecursiveIterator
     */
    public function beginIteration() {}

    /**
     * @return RecursiveIterator
     */
    public function callGetChildren() {}

    /**
     * @return bool
     */
    public function callHasChildren() {}

    /**
     * @param RecursiveIterator<K, V>|IteratorAggregate<K, V> $iterator
     * @param int $flags
     * @param 0|2|4|16|18|20|256|258|260|272|274|276 $cachingIteratorFlags
     * @param RecursiveTreeIterator::LEAVES_ONLY|RecursiveTreeIterator::SELF_FIRST|RecursiveTreeIterator::CHILD_FIRST $mode
     */
    public function __construct(
        $iterator,
        int $flags = self::BYPASS_KEY,
        int $cachingIteratorFlags = self::CATCH_GET_CHILD,
        int $mode = self::SELF_FIRST,
    ) {}

    /**
     * @return null|V
     * @ignore-nullable-return
     */
    public function current() {}

    public function endChildren(): void {}

    public function endIteration(): void {}

    public function getEntry(): string {}

    public function getPostfix(): string {}

    public function getPrefix(): string {}

    /**
     * @return null|K
     * @ignore-nullable-return
     */
    public function key() {}

    public function next(): void {}

    public function nextElement(): void {}

    public function rewind(): void {}

    public function setPostfix(string $postfix): void {}

    public function setPrefixPart(int $part, string $value): void {}

    public function valid(): bool {}
}

/**
 * @template K of array-key
 * @template V
 *
 * @template-implements IteratorAggregate<K, V>
 * @template-implements ArrayAccess<K, V>
 */
class ArrayObject implements IteratorAggregate, ArrayAccess, Serializable, Countable
{
    public function __debugInfo(): array {}

    public function __serialize(): array {}

    public function __unserialize(array $data): void {}

    const STD_PROP_LIST = 1;
    const ARRAY_AS_PROPS = 2;

    /**
     * @param array<K, V>|object $array
     * @param int $flags
     * @param class-string<ArrayIterator> $iteratorClass
     */
    public function __construct($array = [], $flags = 0, $iteratorClass = 'ArrayIterator') {}

    /**
     * @param K $key
     *
     * @return bool
     */
    public function offsetExists($key) {}

    /**
     * @param K $key
     *
     * @return V
     */
    public function offsetGet($key) {}

    /**
     * @param K|null $key
     * @param V $value
     *
     * @return void
     */
    public function offsetSet($key, $value) {}

    /**
     * @param K $key
     *
     * @return void
     */
    public function offsetUnset($key) {}

    /**
     * @param V $value
     *
     * @return void
     */
    public function append($value) {}

    /**
     * @return array<K, V>
     */
    public function getArrayCopy() {}

    /**
     * @return int
     */
    public function count() {}

    /**
     * @return int
     */
    public function getFlags() {}

    /**
     * @param int $flags
     *
     * @return void
     */
    public function setFlags($flags) {}

    /**
     * @param int $flags
     *
     * @return true
     */
    public function asort($flags = 0) {}

    /**
     * @param int $flags
     *
     * @return true
     */
    public function ksort($flags = 0) {}

    /**
     * @param (callable(V, V): int) $callback
     *
     * @return true
     */
    public function uasort($callback) {}

    /**
     * @param (callable(K, K):int) $callback
     *
     * @return true
     */
    public function uksort($callback) {}

    /**
     * @return true
     */
    public function natsort() {}

    /**
     * @return true
     */
    public function natcasesort() {}

    /**
     * @param string $data
     *
     * @return void
     */
    public function unserialize($data) {}

    /**
     * @return string
     */
    public function serialize() {}

    /**
     * @return ArrayIterator<K, V>
     */
    public function getIterator() {}

    /**
     * @return array
     */
    public function exchangeArray(object|array $array) {}

    /**
     * @param class-string<ArrayIterator> $iteratorClass
     *
     * @return void
     */
    public function setIteratorClass($iteratorClass) {}

    /**
     * @return class-string<ArrayIterator<K, V>>|class-string<ArrayObject<K, V>>
     */
    public function getIteratorClass() {}
}

/**
 * @template K as array-key
 * @template V
 *
 * @template-implements SeekableIterator<K, V>
 * @template-implements ArrayAccess<K, V>
 */
class ArrayIterator implements SeekableIterator, ArrayAccess, Serializable, Countable
{
    public function __debugInfo(): array {}

    public function __serialize(): array {}

    public function __unserialize(array $data): void {}

    const STD_PROP_LIST = 1;
    const ARRAY_AS_PROPS = 2;

    /**
     * @param array<K, V> $array
     * @param int $flags
     */
    public function __construct($array = [], $flags = 0) {}

    /**
     * @param K $key
     *
     * @return bool
     */
    public function offsetExists($key) {}

    /**
     * @param K $key
     *
     * @return V|null
     *
     * @ignore-nullable-return
     */
    public function offsetGet($key) {}

    /**
     * @param K|null $key
     *
     * @param V $value
     *
     * @return void
     */
    public function offsetSet($key, $value) {}

    /**
     * @param K $key
     *
     * @return void
     */
    public function offsetUnset($key) {}

    /**
     * @param V $value
     *
     * @return void
     */
    public function append($value) {}

    /**
     * @return array<K, V>
     */
    public function getArrayCopy() {}

    /**
     * @return int
     */
    public function count() {}

    /**
     * @return int
     */
    #[Deprecated(since: '8.6')]
    public function getFlags() {}

    /**
     * @param int $flags
     *
     * @return void
     */
    #[Deprecated(since: '8.6')]
    public function setFlags($flags) {}

    /**
     * @param int $flags
     *
     * @return true
     */
    #[Deprecated(since: '8.6')]
    public function asort($flags = 0) {}

    /**
     * @param int $flags
     *
     * @return true
     */
    #[Deprecated(since: '8.6')]
    public function ksort($flags = 0) {}

    /**
     * @param (callable(V,V): int) $callback
     *
     * @return true
     */
    #[Deprecated(since: '8.6')]
    public function uasort($callback) {}

    /**
     * @param (callable(K,K): int) $callback
     *
     * @return true
     */
    #[Deprecated(since: '8.6')]
    public function uksort($callback) {}

    /**
     * @return true
     */
    #[Deprecated(since: '8.6')]
    public function natsort() {}

    /**
     * @return true
     */
    #[Deprecated(since: '8.6')]
    public function natcasesort() {}

    /**
     * @param string $data
     *
     * @return void
     */
    #[Deprecated(since: '8.6')]
    public function unserialize($data) {}

    /**
     * @return string
     */
    #[Deprecated(since: '8.6')]
    public function serialize() {}

    /**
     * @return void
     */
    public function rewind() {}

    /**
     * @return V|null
     *
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     *
     * @ignore-nullable-return
     */
    public function key() {}

    /**
     * @return void
     */
    public function next() {}

    /**
     * @return bool
     */
    public function valid() {}

    /**
     * @param int $offset
     *
     * @return void
     */
    public function seek($offset) {}
}

/**
 * @template K
 * @template V
 *
 * @template-implements RecursiveIterator<K, V>
 * @template-extends ArrayIterator<K, V>
 */
class RecursiveArrayIterator extends ArrayIterator implements RecursiveIterator
{
    const STD_PROP_LIST = 1;
    const ARRAY_AS_PROPS = 2;
    const CHILD_ARRAYS_ONLY = 4;

    /**
     * @return ?RecursiveArrayIterator<K, V>
     */
    public function getChildren() {}

    /**
     * @return bool
     */
    public function hasChildren() {}

    /**
     * @return V|null
     *
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return K|null
     *
     * @ignore-nullable-return
     */
    public function key() {}
}

class SplFileInfo implements Stringable
{
    public function __construct(string $filename) {}

    public function getPath(): string {}

    public function getFilename(): string {}

    public function getExtension(): string {}

    public function getBasename(string $suffix = ''): string {}

    public function getPathname(): string {}

    public function getPerms(): int|false {}

    /**
     * @throws RuntimeException
     */
    public function getInode(): int|false {}

    /**
     * @throws RuntimeException
     */
    public function getSize(): int|false {}

    /**
     * @throws RuntimeException
     */
    public function getOwner(): int|false {}

    /**
     * @throws RuntimeException
     */
    public function getGroup(): int|false {}

    /**
     * @throws RuntimeException
     */
    public function getATime(): int|false {}

    public function getMTime(): int|false {}

    /**
     * @throws RuntimeException
     */
    public function getCTime(): int|false {}

    /**
     * @throws RuntimeException
     */
    public function getType(): string|false {}

    public function isWritable(): bool {}

    public function isReadable(): bool {}

    public function isExecutable(): bool {}

    public function isFile(): bool {}

    public function isDir(): bool {}

    public function isLink(): bool {}

    /**
     * @throws RuntimeException
     */
    public function getLinkTarget(): string|false {}

    public function getRealPath(): string|false {}

    /**
     * @template T of SplFileInfo
     *
     * @param null|class-string<T> $class
     *
     * @return ($class is null ? SplFileInfo : T)
     */
    public function getFileInfo(?string $class = null): SplFileInfo {}

    /**
     * @template T of SplFileInfo
     *
     * @param null|class-string<T> $class
     *
     * @return ($class is null ? null|SplFileInfo : null|T)
     */
    public function getPathInfo(?string $class = null): ?SplFileInfo {}

    /**
     * @param null|resource $context
     *
     * @throws RuntimeException
     */
    public function openFile(string $mode = 'r', bool $useIncludePath = false, $context = null): SplFileObject {}

    /**
     * @template T of SplFileInfo
     *
     * @param class-string<T> $class
     */
    public function setFileClass(string $class = SplFileObject::class): void {}

    /**
     * @template T of SplFileInfo
     *
     * @param class-string<T> $class
     */
    public function setInfoClass(string $class = SplFileInfo::class): void {}

    /**
     * @return string
     */
    public function __toString(): string {}

    final public function _bad_state_ex(): void {}

    public function __debugInfo(): array {}
}

/**
 * @template-implements SeekableIterator<int, DirectoryIterator>
 */
class DirectoryIterator extends SplFileInfo implements SeekableIterator
{
    public function __construct(string $directory) {}

    /**
     * @return null|DirectoryIterator
     *
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return null|int
     *
     * @ignore-nullable-return
     */
    public function key() {}

    /**
     * @return void
     */
    public function next() {}

    /**
     * @return void
     */
    public function rewind() {}

    /**
     * @param int $offset
     */
    public function seek($offset) {}

    /**
     * @return bool
     */
    public function valid() {}

    public function isDot(): bool {}
}

/**
 * @implements Iterator<string, string|SplFileInfo>
 */
class FilesystemIterator extends DirectoryIterator implements Iterator
{
    const OTHER_MODE_MASK = 28672;
    const CURRENT_AS_PATHNAME = 32;
    const CURRENT_AS_FILEINFO = 0;
    const CURRENT_AS_SELF = 16;
    const CURRENT_MODE_MASK = 240;
    const KEY_AS_PATHNAME = 0;
    const KEY_AS_FILENAME = 256;
    const FOLLOW_SYMLINKS = 512;
    const KEY_MODE_MASK = 3840;
    const NEW_CURRENT_AND_KEY = 256;
    const SKIP_DOTS = 4096;
    const UNIX_PATHS = 8192;

    public function __construct(
        string $directory,
        int $flags = self::KEY_AS_PATHNAME | self::CURRENT_AS_FILEINFO | self::SKIP_DOTS,
    ) {}

    /**
     * @return string|SplFileInfo|null
     *
     * @ignore-nullable-return
     */
    public function current(): string|SplFileInfo|null {}

    /**
     * @return string|null
     *
     * @ignore-nullable-return
     */
    public function key() {}

    /**
     * @return int
     */
    public function getFlags() {}

    /**
     * @param int $flags
     *
     * @return void
     */
    public function setFlags($flags) {}
}

/**
 * @template-implements RecursiveIterator<string, RecursiveDirectoryIterator|string|SplFileInfo>
 * @template-implements SeekableIterator<string, RecursiveDirectoryIterator|string|SplFileInfo>
 */
class RecursiveDirectoryIterator extends FilesystemIterator implements RecursiveIterator, SeekableIterator
{
    const CURRENT_AS_PATHNAME = 32;
    const CURRENT_AS_FILEINFO = 0;
    const CURRENT_AS_SELF = 16;
    const CURRENT_MODE_MASK = 240;
    const KEY_AS_PATHNAME = 0;
    const KEY_AS_FILENAME = 256;
    const FOLLOW_SYMLINKS = 512;
    const KEY_MODE_MASK = 3840;
    const NEW_CURRENT_AND_KEY = 256;
    const SKIP_DOTS = 4096;
    const UNIX_PATHS = 8192;

    public function __construct(string $directory, int $flags = self::KEY_AS_PATHNAME | self::CURRENT_AS_FILEINFO) {}

    public function getChildren(): RecursiveDirectoryIterator {}

    public function hasChildren(bool $allowLinks = false): bool {}

    public function getSubPath(): string {}

    public function getSubPathname(): string {}

    /**
     * @return RecursiveDirectoryIterator|string|SplFileInfo|null
     *
     * @ignore-nullable-return
     */
    public function current() {}

    /**
     * @return string|null
     *
     * @ignore-nullable-return
     */
    public function key() {}
}

/**
 * @template-extends FilesystemIterator<string, GlobIterator|SplFileInfo|string>
 */
class GlobIterator extends FilesystemIterator implements Countable
{
    public function __construct(string $pattern, int $flags = FilesystemIterator::KEY_AS_PATHNAME | FilesystemIterator::CURRENT_AS_FILEINFO) {}

    /**
     * @return int<0, max>
     */
    public function count() {}
}

class SplFileObject extends SplFileInfo implements RecursiveIterator, SeekableIterator
{
    public const DROP_NEW_LINE = 1;
    public const READ_AHEAD = 2;
    public const SKIP_EMPTY = 4;
    public const READ_CSV = 8;

    /**
     * @param resource|null $context
     *
     * @throws RuntimeException
     * @throws LogicException
     */
    public function __construct(string $filename, string $mode = 'r', bool $useIncludePath = false, $context = null) {}

    /**
     * @throws RuntimeException
     */
    public function rewind(): void {}

    public function eof(): bool {}

    public function valid(): bool {}

    /**
     * @throws RuntimeException
     */
    public function fgets(): string {}

    public function fread(int $length): string|false {}

    /**
     * @return array|false|null
     */
    #[Deprecated(since: '8.6')]
    public function fgetcsv(string $separator = ',', string $enclosure = "\"", string $escape = "\\") {}

    #[Deprecated(since: '8.6')]
    public function fputcsv(
        array $fields,
        string $separator = ',',
        string $enclosure = '"',
        string $escape = "\\",
        string $eol = PHP_EOL,
    ): int|false {}

    #[Deprecated(since: '8.6')]
    public function setCsvControl(string $separator = ',', string $enclosure = "\"", string $escape = "\\"): void {}

    #[Deprecated(since: '8.6')]
    public function getCsvControl(): array {}

    /**
     * @param-out int $wouldBlock
     */
    public function flock(int $operation, &$wouldBlock = null): bool {}

    public function fflush(): bool {}

    public function ftell(): int|false {}

    public function fseek(int $offset, int $whence = SEEK_SET): int {}

    public function fgetc(): string|false {}

    public function fpassthru(): int {}

    /**
     * @param-out int|float|string|null $vars
     */
    public function fscanf(string $format, mixed &...$vars): array|int|null {}

    public function fwrite(string $data, int $length = 0): int|false {}

    public function fstat(): array {}

    public function ftruncate(int $size): bool {}

    public function current(): string|array|false {}

    public function key(): int {}

    public function next(): void {}

    public function setFlags(int $flags): void {}

    public function getFlags(): int {}

    /**
     * @throws DomainException
     */
    public function setMaxLineLen(int $maxLength): void {}

    /**
     * @return int<0, max>
     */
    public function getMaxLineLen(): int {}

    /**
     * @return bool
     */
    public function hasChildren() {}

    /**
     * @return null|RecursiveIterator
     */
    public function getChildren() {}

    /**
     * @throws LogicException
     */
    public function seek(int $line): void {}

    public function getCurrentLine(): string {}

    public function __toString(): string {}
}

class SplTempFileObject extends SplFileObject
{
    /**
     * @throws RuntimeException
     */
    public function __construct(int $maxMemory = 2097152) {}
}

/**
 * @template V
 * @template-implements Iterator<int, V>
 * @template-implements ArrayAccess<int, V>
 */
class SplDoublyLinkedList implements Iterator, Countable, ArrayAccess, Serializable
{
    public const IT_MODE_LIFO = 2;
    public const IT_MODE_FIFO = 0;
    public const IT_MODE_DELETE = 1;
    public const IT_MODE_KEEP = 0;

    /**
     * @param V $value
     */
    public function add(int $index, mixed $value): void {}

    /**
     * @return V
     */
    public function pop(): mixed {}

    /**
     * @return V
     */
    public function shift(): mixed {}

    /**
     * @param V $value
     */
    public function push(mixed $value): void {}

    /**
     * @param V $value
     */
    public function unshift(mixed $value): void {}

    /**
     * @return V
     */
    public function top(): mixed {}

    /**
     * @return V
     */
    public function bottom(): mixed {}

    public function count(): int {}

    public function isEmpty(): bool {}

    public function setIteratorMode(int $mode): int {}

    public function getIteratorMode(): int {}

    public function offsetExists($index): bool {}

    /**
     * @return V
     */
    public function offsetGet($index): mixed {}

    /**
     * @param V $value
     */
    public function offsetSet($index, mixed $value): void {}

    public function offsetUnset($index): void {}

    public function rewind(): void {}

    /**
     * @return V
     */
    public function current(): mixed {}

    public function key(): int {}

    public function next(): void {}

    public function prev(): void {}

    public function valid(): bool {}

    public function unserialize(string $data): void {}

    public function serialize(): string {}

    public function __debugInfo(): array {}

    public function __serialize(): array {}

    public function __unserialize(array $data): void {}
}

/**
 * @template V
 */
class SplQueue extends SplDoublyLinkedList
{
    /**
     * @param V $value
     */
    public function enqueue(mixed $value): void {}

    /**
     * @return V
     */
    public function dequeue(): mixed {}

    /**
     * @param int $mode
     *
     * @return void
     */
    public function setIteratorMode($mode) {}
}

/**
 * @template V
 * @template-extends SplDoublyLinkedList<V>
 */
class SplStack extends SplDoublyLinkedList
{
    /**
     * @param int $mode
     *
     * @return void
     */
    public function setIteratorMode($mode) {}
}

/**
 * @template V
 * @template-implements Iterator<int, V>
 */
abstract class SplHeap implements Iterator, Countable
{
    #[Mago\AvailableSince(80500)]
    public function __serialize(): array {}

    #[Mago\AvailableSince(80500)]
    public function __unserialize(array $data): void {}

    /**
     * @return V
     */
    public function extract(): mixed {}

    /**
     * @param V $value
     */
    public function insert(mixed $value): bool {}

    /**
     * @return V
     */
    public function top(): mixed {}

    public function count(): int {}

    public function isEmpty(): bool {}

    public function rewind(): void {}

    /**
     * @return V
     */
    public function current(): mixed {}

    public function key(): int {}

    public function next(): void {}

    public function valid(): bool {}

    public function recoverFromCorruption(): bool {}

    /**
     * @param V $value1
     * @param V $value2
     *
     * @return int
     */
    abstract protected function compare($value1, $value2);

    public function isCorrupted(): bool {}

    public function __debugInfo(): array {}
}

/**
 * @template V
 * @template-extends SplHeap<V>
 */
class SplMinHeap extends SplHeap
{
    /**
     * @param V $value1
     * @param V $value2
     *
     * @return int
     */
    protected function compare(mixed $value1, mixed $value2): int {}

    /**
     * @return V
     */
    public function extract() {}

    /**
     * @param V $value
     *
     * @return true
     */
    public function insert($value) {}

    /**
     * @return V
     */
    public function top() {}

    /**
     * @return int
     */
    public function count() {}

    /**
     * @return bool
     */
    public function isEmpty() {}

    /**
     * @return void
     */
    public function rewind() {}

    /**
     * @return V
     */
    public function current() {}

    /**
     * @return int
     */
    public function key() {}

    /**
     * @return void
     */
    public function next() {}

    /**
     * @return bool
     */
    public function valid() {}

    /**
     * @return void
     */
    public function recoverFromCorruption() {}
}

/**
 * @template V
 * @template-extends SplHeap<V>
 */
class SplMaxHeap extends SplHeap
{
    /**
     * @param V $value1
     * @param V $value2
     *
     * @return int
     */
    protected function compare(mixed $value1, mixed $value2): int {}
}

/**
 * @template TPriority
 * @template V
 *
 * @template-implements Iterator<int, V>
 */
class SplPriorityQueue implements Iterator, Countable
{
    #[Mago\AvailableSince(80500)]
    public function __serialize(): array {}

    #[Mago\AvailableSince(80500)]
    public function __unserialize(array $data): void {}

    public const EXTR_BOTH = 3;
    public const EXTR_PRIORITY = 2;
    public const EXTR_DATA = 1;

    /**
     * @param TPriority $priority1
     * @param TPriority $priority2
     */
    public function compare(mixed $priority1, mixed $priority2): int {}

    /**
     * @param V $value
     * @param TPriority $priority
     */
    public function insert(mixed $value, mixed $priority): true {}

    public function setExtractFlags(int $flags): int {}

    /**
     * @return V
     */
    public function top(): mixed {}

    /**
     * @return V
     */
    public function extract(): mixed {}

    public function count(): int {}

    public function isEmpty(): bool {}

    public function rewind(): void {}

    /**
     * @return V
     */
    public function current(): mixed {}

    /**
     * @return int
     */
    public function key(): int {}

    /**
     * @return void
     */
    public function next(): void {}

    /**
     * @return bool
     */
    public function valid(): bool {}

    public function recoverFromCorruption(): true {}

    public function isCorrupted(): bool {}

    public function getExtractFlags(): int {}

    public function __debugInfo(): array {}
}

/**
 * @template V
 *
 * @template-implements ArrayAccess<int, V>
 * @template-implements IteratorAggregate<int, V>
 */
class SplFixedArray implements ArrayAccess, Countable, IteratorAggregate, JsonSerializable
{
    public function __construct(int $size = 0) {}

    /**
     * @return int<0, max>
     */
    public function count(): int {}

    /**
     * @return list<V>
     */
    public function toArray(): array {}

    public static function fromArray(array $array, bool $preserveKeys = true): SplFixedArray {}

    /**
     * @return int<0, max>
     */
    public function getSize(): int {}

    /**
     * @return bool
     */
    public function setSize(int $size) {}

    /**
     * @param int $index
     */
    public function offsetExists($index): bool {}

    /**
     * @param int $index
     *
     * @return V
     */
    public function offsetGet($index): mixed {}

    /**
     * @param int $index
     * @param V $value
     */
    public function offsetSet($index, mixed $value): void {}

    /**
     * @param int $index
     */
    public function offsetUnset($index): void {}

    /**
     * @return void
     */
    #[Mago\AvailableUntil(70499)]
    public function rewind() {}

    /**
     * @return v
     */
    #[Mago\AvailableUntil(70499)]
    public function current() {}

    /**
     * @return int
     */
    #[Mago\AvailableUntil(70499)]
    public function key() {}

    /**
     * @return void
     */
    #[Mago\AvailableUntil(70499)]
    public function next() {}

    /**
     * @return bool
     */
    #[Mago\AvailableUntil(70499)]
    public function valid(): bool {}

    #[Deprecated('The function is deprecated', since: '8.4')]
    public function __wakeup(): void {}

    #[Mago\AvailableSince(80200)]
    public function __serialize(): array {}

    #[Mago\AvailableSince(80200)]
    public function __unserialize(array $data): void {}

    /**
     * @return Iterator<int, V>
     */
    public function getIterator(): Iterator {}

    #[Mago\AvailableSince(80100)]
    public function jsonSerialize(): array {}
}

interface SplObserver
{
    public function update(SplSubject $subject): void;
}

interface SplSubject
{
    public function attach(SplObserver $observer): void;

    public function detach(SplObserver $observer): void;

    public function notify(): void;
}

/**
 * @template O of object
 * @template V
 *
 * @template-implements SeekableIterator<int, O>
 * @template-implements ArrayAccess<O, V>
 */
class SplObjectStorage implements Countable, SeekableIterator, Serializable, ArrayAccess
{
    /**
     * @param O $object
     * @param V $info
     */
    #[Deprecated(since: '8.5', message: 'use method SplObjectStorage::offsetSet() instead')]
    public function attach(object $object, mixed $info = null): void {}

    /**
     * @param O $object
     *
     * @return void
     */
    #[Deprecated(since: '8.5', message: 'use method SplObjectStorage::offsetUnset() instead')]
    public function detach(object $object): void {}

    /**
     * @param O $object
     */
    #[Deprecated(since: '8.5', message: 'use method SplObjectStorage::offsetExists() instead')]
    public function contains(object $object): bool {}

    /**
     * @param SplObjectStorage<O, V> $storage
     */
    public function addAll(SplObjectStorage $storage): int {}

    public function removeAll(SplObjectStorage $storage): int {}

    public function removeAllExcept(SplObjectStorage $storage): int {}

    /**
     * @return V
     */
    public function getInfo(): mixed {}

    /**
     * @param V $info
     */
    public function setInfo(mixed $info): void {}

    /**
     * @param int $mode
     *
     * @return int
     */
    public function count(int $mode = COUNT_NORMAL): int {}

    /**
     * @return void
     */
    public function rewind(): void {}

    /**
     * @return bool
     */
    public function valid(): bool {}

    /**
     * @return int
     */
    public function key(): int {}

    /**
     * @return O
     */
    public function current(): object {}

    /**
     * @return void
     */
    public function next(): void {}

    public function unserialize(string $data): void {}

    public function serialize(): string {}

    /**
     * @param O $object
     */
    public function offsetExists($object): bool {}

    /**
     * @param O $object
     * @param V $info
     *
     * @return void
     */
    public function offsetSet(mixed $object, mixed $info = null): void {}

    /**
     * @param O $object
     */
    public function offsetUnset($object): void {}

    /**
     * @param O $object
     *
     * @return V
     */
    public function offsetGet($object): mixed {}

    /**
     * @param O $object
     */
    public function getHash(object $object): string {}

    public function __serialize(): array {}

    public function __unserialize(array $data): void {}

    public function __debugInfo(): array {}

    #[Mago\AvailableSince(80400)]
    public function seek(int $offset): void {}
}

/**
 * @implements Iterator<array<array-key, mixed>, array<array-key, mixed>>
 */
class MultipleIterator implements Iterator
{
    public const MIT_NEED_ANY = 0;
    public const MIT_NEED_ALL = 1;
    public const MIT_KEYS_NUMERIC = 0;
    public const MIT_KEYS_ASSOC = 2;

    public function __construct(int $flags = MultipleIterator::MIT_NEED_ALL | MultipleIterator::MIT_KEYS_NUMERIC) {}

    public function getFlags(): int {}

    public function setFlags(int $flags): void {}

    public function attachIterator(Iterator $iterator, int|string|null $info = null): void {}

    public function detachIterator(Iterator $iterator): void {}

    public function containsIterator(Iterator $iterator): bool {}

    public function countIterators(): int {}

    public function rewind(): void {}

    public function valid(): bool {}

    public function key(): array {}

    /**
     * @throws RuntimeException
     * @throws InvalidArgumentException
     */
    public function current(): array {}

    public function next(): void {}

    public function __debugInfo(): array {}
}

/**
 * @return list<class-string>
 */
#[Deprecated(since: '8.6', message: 'use ReflectionExtension::getClassNames() instead')]
function spl_classes(): array {}

/**
 * @param class-string $class
 */
function spl_autoload(string $class, ?string $file_extensions = null): void {}

function spl_autoload_extensions(?string $file_extensions = null): string {}

/**
 * @param null|(callable(class-string): void) $callback
 *
 * @throws TypeError
 */
function spl_autoload_register(?callable $callback = null, bool $throw = true, bool $prepend = false): bool {}

/**
 * @param (callable(class-string): void) $callback
 */
function spl_autoload_unregister(callable $callback): bool {}

/**
 * @return list<(callable(class-string): void)>
 */
function spl_autoload_functions(): array {}

/**
 * @param class-string $class
 */
function spl_autoload_call(string $class): void {}

/**
 * @return non-falsy-string
 *
 * @pure
 */
#[Deprecated(since: '8.6', message: 'consider using spl_object_id() instead')]
function spl_object_hash(object $object): string {}

/**
 * @pure
 */
function spl_object_id(object $object): int {}

/**
 * @template K
 * @template V
 *
 * @param Traversable<K, V>|array<K, V> $iterator <p>
 *
 * @return ($preserve_keys is true ? array<K, V> : list<V>)
 */
function iterator_to_array(Traversable|array $iterator, bool $preserve_keys = true): array {}

/**
 * @return int<0, max>
 */
function iterator_count(Traversable|array $iterator): int {}

function iterator_apply(Traversable $iterator, callable $callback, ?array $args = null): int {}

/**
 * @param object|class-string $object_or_class
 *
 * @return ($object_or_class is object ? array<class-string, class-string> : array<class-string, class-string>|false)
 *
 * @pure
 */
function class_parents($object_or_class, bool $autoload = true): array|false {}

/**
 * @param object|class-string $object_or_class
 *
 * @return ($object_or_class is object ? array<trait-string, trait-string> : array<trait-string, trait-string>|false)
 *
 * @pure
 */
function class_uses($object_or_class, bool $autoload = true): array|false {}

/**
 * @param object|class-string $object_or_class
 *
 * @return ($object_or_class is object ? array<interface-string, interface-string> : array<interface-string, interface-string>|false)
 *
 * @pure
 */
function class_implements($object_or_class, bool $autoload = true): array|false {}
