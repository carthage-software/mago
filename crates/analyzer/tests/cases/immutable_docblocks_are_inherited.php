<?php

declare(strict_types=1);

namespace ImmutableDocblocksAreInherited;

/** @immutable */
interface Value {}

/** @immutable */
abstract class Base
{
    public int $id = 0;
}

class Child extends Base
{
    public int $size = 0;

    public static int $created = 0;

    private int $hash = 0;

    /** @phpstan-allow-private-mutation */
    public int $reads = 0;

    public function __construct(int $size)
    {
        $this->id = 1;
        $this->size = $size;
        self::$created++;
    }

    public function withSize(int $size): static
    {
        $copy = clone $this;
        $copy->size = $size;

        return $copy;
    }

    public function read(): int
    {
        $this->reads++;

        return $this->hash;
    }

    public function resize(int $size): void
    {
        $this->size = $size; // @mago-expect analysis:invalid-property-write
    }
}

final class GrandChild extends Child
{
    public string $name = '';
}

final class Amount implements Value
{
    public int $cents = 0;
}

trait HasLabel
{
    public string $label = '';
}

/** @immutable */
final class Labelled
{
    use HasLabel;
}

final class FreelyLabelled
{
    use HasLabel;
}

class Mutable
{
    /** @readonly */
    public int $fixed = 0;

    /** @readonly */
    private int $hidden = 0;

    public int $free = 0;

    public function hidden(): int
    {
        return $this->hidden;
    }
}

class Redeclares extends Mutable
{
    public int $fixed = 0;

    public int $hidden = 0;
}

final class RedeclaresAgain extends Redeclares
{
    public int $fixed = 0;
}

/** @immutable */
final class PromisesMore extends Mutable {}

function touch_everything(): void
{
    echo 'touched';
}

function write(
    Child $child,
    GrandChild $grand_child,
    Amount $amount,
    Labelled $labelled,
    FreelyLabelled $freely_labelled,
    Mutable $mutable,
    Redeclares $redeclares,
    RedeclaresAgain $redeclares_again,
    PromisesMore $promises_more,
): void {
    if ($child->size === 5) {
        touch_everything();

        \Mago\confirm($child->size, 'int(5)');
    }

    $child->id = 1; // @mago-expect analysis:invalid-property-write
    $child->size = 1; // @mago-expect analysis:invalid-property-write
    $grand_child->name = 'a'; // @mago-expect analysis:invalid-property-write
    $grand_child->size = 1; // @mago-expect analysis:invalid-property-write
    $amount->cents = 1; // @mago-expect analysis:invalid-property-write
    $labelled->label = 'a'; // @mago-expect analysis:invalid-property-write
    $redeclares->fixed = 1; // @mago-expect analysis:invalid-property-write
    $redeclares_again->fixed = 1; // @mago-expect analysis:invalid-property-write
    $promises_more->free = 1; // @mago-expect analysis:invalid-property-write
    unset($child->size); // @mago-expect analysis:invalid-unset

    Child::$created = 0;
    $freely_labelled->label = 'a';
    $mutable->free = 1;
    $redeclares->hidden = 1;
}
