<?php

declare(strict_types=1);

class Base {}

class Item extends Base
{
    /** @param list<parent> $items */
    public function take(array $items): int
    {
        return count($items);
    }

    /** @param Closure(parent): void $callback */
    public function with(Closure $callback): void
    {
        $callback($this);
    }

    /** @return list<parent> */
    public function all(): array
    {
        return [$this];
    }
}

final class Child extends Item {}

trait Inner
{
    public function me(): self
    {
        return $this;
    }

    public function join(self $other): bool
    {
        return $other === $this;
    }
}

trait Outer
{
    use Inner;
}

class Member
{
    use Outer;
}

final class Member2 extends Member
{
    public function extra(): int
    {
        return 1;
    }
}

function parent_is_that_of_the_declaring_class(Child $child): int
{
    $child->with(static function ($value): void {
        \Mago\confirm($value, 'Base');
    });
    \Mago\confirm($child->all(), 'list<Base>');

    return $child->take([new Base()]);
}

function self_of_a_nested_trait(Member2 $member): bool
{
    \Mago\confirm($member->me(), 'Member');

    return $member->join(new Member());
}

function callable_returns_the_class_that_uses_the_trait(Member2 $member): int
{
    $me = $member->me(...);

    // @mago-expect analysis:non-existent-method
    // @mago-expect analysis:mixed-return-statement
    return $me()->extra();
}
