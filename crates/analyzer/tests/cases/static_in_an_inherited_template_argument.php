<?php

declare(strict_types=1);

class InheritedStaticModel {}

/**
 * @template T of InheritedStaticModel
 */
class InheritedStaticFactory
{
    /**
     * @param T $model
     */
    public function accept(mixed $model): string
    {
        return $model::class;
    }
}

/**
 * @template T of InheritedStaticFactory
 */
trait HasInheritedStaticFactory
{
    /**
     * @return T|null
     */
    public static function factory(): ?InheritedStaticFactory
    {
        return null;
    }
}

/**
 * @require-extends InheritedStaticModel
 */
trait UsesInheritedStaticFactory
{
    /** @use HasInheritedStaticFactory<InheritedStaticFactory<static>> */
    use HasInheritedStaticFactory;
}

class InheritedStaticPost extends InheritedStaticModel
{
    /** @use HasInheritedStaticFactory<InheritedStaticFactory<static>> */
    use HasInheritedStaticFactory;
}

class InheritedStaticSubPost extends InheritedStaticPost {}

class InheritedStaticPage extends InheritedStaticModel
{
    use UsesInheritedStaticFactory;
}

/**
 * @template T
 */
interface GivesInheritedStatic
{
    /**
     * @return T
     */
    public function give(): mixed;

    /**
     * @return list<T>
     */
    public function give_all(): array;
}

/**
 * @implements GivesInheritedStatic<static>
 */
abstract class InheritedStaticNode implements GivesInheritedStatic
{
    public function same(): static
    {
        return $this->give();
    }
}

abstract class InheritedStaticLeaf extends InheritedStaticNode {}

/**
 * @return InheritedStaticFactory<InheritedStaticPost>|null
 */
function inherited_static_of_a_class(): ?InheritedStaticFactory
{
    return InheritedStaticPost::factory();
}

/**
 * @return InheritedStaticFactory<InheritedStaticSubPost>|null
 */
function inherited_static_of_a_subclass(): ?InheritedStaticFactory
{
    return InheritedStaticSubPost::factory();
}

/**
 * @return InheritedStaticFactory<InheritedStaticPage>|null
 */
function inherited_static_of_a_trait_of_a_trait(): ?InheritedStaticFactory
{
    return InheritedStaticPage::factory();
}

function inherited_static_of_an_object(InheritedStaticLeaf $leaf): InheritedStaticLeaf
{
    return $leaf->give();
}

/**
 * @return list<InheritedStaticLeaf>
 */
function inherited_static_in_a_list(InheritedStaticLeaf $leaf): array
{
    return $leaf->give_all();
}
