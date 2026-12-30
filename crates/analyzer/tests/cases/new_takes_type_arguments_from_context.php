<?php

namespace NewTakesTypeArgumentsFromContext;

/** @template T */
interface Coll
{
    /** @return list<T> */
    public function all(): array;
}

/**
 * @template T
 * @implements Coll<T>
 */
abstract class Base implements Coll {
    /** @param list<T> $items */
    public function __construct(protected array $items = [], public ?int $size = null) {}

    public function all(): array
    {
        return $this->items;
    }
}
/**
 * @template T
 * @extends Base<T>
 */
class Mid extends Base {}
/**
 * @template U
 * @extends Mid<U>
 */
final class Leaf extends Mid {}
/**
 * @template T
 */
final class Handler {
    /** @param callable(T): void $cb */
    public function __construct(private $cb) {}

    /** @param T $value */
    public function handle(mixed $value): void
    {
        ($this->cb)($value);
    }
}
/** @template T */
final class Set {
    /** @var array<T> */
    private array $v;
    /** @param T ...$v */
    public function __construct(mixed ...$v) { $this->v = $v; }

    /** @return array<T> */
    public function all(): array
    {
        return $this->v;
    }
}
/**
 * @template K
 * @template V
 */
final class Pair {
    /**
     * @param K $k
     * @param V $v
     */
    public function __construct(public mixed $k, public mixed $v) {}
}
/** @return Coll<int|string> */
function a(): Coll
{
    return new Leaf([1]);
}

/** @return Coll<int|string> */
function a2(): Coll
{
    return new Leaf(items: [1], size: 3);
}

/** @return Coll<int|string> */
function a3(): Coll
{
    /** @mago-expect analysis:invalid-return-statement */
    return new Leaf([1.5]);
}

/** @return Base<int|string> */
function a4(): Base
{
    return new Mid([1]);
}

/** @return Handler<int|string> */
function h(): Handler
{
    /** @mago-expect analysis:invalid-return-statement */
    return new Handler(function (int $i): void {
        echo $i;
    });
}

/** @return Handler<int> */
function h2(): Handler
{
    return new Handler(function (int|string $i): void {
        echo $i;
    });
}

/** @return Set<int|string> */
function s(): Set
{
    return new Set(1, 2);
}

/** @return Set<int|string> */
function s2(): Set
{
    return new Set(...[1, 2]);
}

/**
 * @param list<int> $l
 * @return Set<int|string>
 */
function s3(array $l): Set
{
    return new Set(...$l);
}

/** @return Set<int|string> */
function s4(): Set
{
    /** @mago-expect analysis:invalid-return-statement */
    return new Set(1, 2.5);
}

/** @return Pair<int|string, null|bool> */
function p(): Pair
{
    return new Pair(1, null);
}

/** @return Pair<int|string, Set<int|string>> */
function p2(): Pair
{
    return new Pair(1, new Set(1));
}

/** @return Pair<int|string, null|bool> */
function p3(): Pair
{
    /** @mago-expect analysis:invalid-return-statement */
    return new Pair(v: 'no', k: 1);
}

final class Holder {
    /** @var list<Set<int|string>> */
    public array $l = [];
    /** @var array{a: Set<int|string>, b: array<string, Set<int|string>>} */
    public array $m;
    /** @var Set<int|string>|null */
    public ?Set $o = null;
    /** @var Set<int|string> */
    public static Set $st;
    /** @var Set<int|string>|null */
    public static ?Set $sn = null;
    /** @var Set<int|string> */
    public Set $hook { get => new Set(1); }
    public function __construct() {
        $this->l[] = new Set(1);
        $this->m = ['a' => new Set(1), 'b' => ['x' => new Set('a')]];
        $this->m['b']['y'] = new Set(2);
        /** @mago-expect analysis:invalid-property-assignment-value */
        $this->m['a'] = new Set(1.5);
        self::$st = new Set(1);
    }
    /** @return Set<int|string> */
    public function o(): Set { return $this->o ??= new Set(1); }
    /** @return Set<int|string> */
    public function o2(): Set { return self::$sn ??= new Set(1); }
    /** @return Set<int|string> */
    public function o3(): Set { return $this->o ?? new Set(1); }
    /** @return Set<int|string> */
    public function o4(): Set { return $this->o ?: new Set(1); }
}
/** @return \Generator<int, Set<int|string>> */
function g(): \Generator
{
    yield new Set(1);
    yield 5 => new Set('a');
    /** @mago-expect analysis:invalid-yield-value-type */
    yield new Set(1.5);
}

/**
 * @param Set<int|string> $s
 * @param list<Set<int|string>> $l
 * @return list<Set<int|string>>
 */
function def(Set $s = new Set(1), array $l = []): array
{
    $l[] = new Set(4);
    $l[] = new Set(4.5);
    /** @mago-expect analysis:invalid-return-statement */
    return $l;
}

/**
 * @template T
 * @param T $t
 * @return Set<T|null>
 */
function n(mixed $t): Set
{
    return new Set($t);
}

/**
 * @template T
 * @param T $t
 * @return Set<T>
 */
function n2(mixed $t, int $i): Set
{
    /** @mago-expect analysis:less-specific-nested-return-statement */
    return new Set($i);
}

/** @param callable(): Set<int|string> $f */
function cb(callable $f): void {}
function cbt(): void
{
    cb(fn() => new Set(1));
    cb(function () {
        return new Set(1);
    });
    cb(fn(): Set => new Set(1));
    /** @mago-expect analysis:invalid-argument */
    cb(fn() => new Set(1.5));
}

/** @return Set<int|string> */
function late(): Set
{
    $s = new Set(1);
    /** @mago-expect analysis:invalid-return-statement */
    return $s;
}

/** @param Set<int|string> $s */
function byval(Set $s): void {}
function v(): void
{
    byval(new Set(1));
    byval(s: new Set(1));
    /** @mago-expect analysis:invalid-argument */
    byval(new Set(1.5));
}

/** @return Set<int>|Set<string> */
function either(): Set
{
    return new Set('a');
}

/** @return Set<int|string>&\Countable */
function inter(): Set
{
    /** @mago-expect analysis:invalid-return-statement */
    return new Set(1);
}

/** @return iterable<int, Set<int|string>> */
function iter(): iterable
{
    return [new Set(1)];
}

/** @return Set<scalar> */
function scal(int $i): Set
{
    return new Set($i);
}

/** @return Set<int|string> */
function thr(bool $b): Set
{
    return $b ? new Set(1) : exit();
}

/** @return Set<int|string> */
function mm(int $b): Set
{
    return match (true) { $b > 1 => new Set(1), $b < 0 => $b === -1 ? new Set('a') : new Set(2), default => exit() };
}

/** @return \ArrayObject<string, int|null> */
function ao(): \ArrayObject
{
    return new \ArrayObject(['a' => 1]);
}

/** @return \ArrayIterator<int, int|string> */
function ai(): \Iterator
{
    return new \ArrayIterator([1, 2]);
}

/** @return \Iterator<int, int|string> */
function ai2(): \Iterator
{
    return new \ArrayIterator([1, 2]);
}

