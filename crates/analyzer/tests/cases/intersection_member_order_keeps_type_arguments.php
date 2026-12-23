<?php

declare(strict_types=1);

/**
 * @template-covariant M of string|null
 */
abstract class IntersectionOrderMember
{
    /**
     * @param M $name
     */
    public function __construct(
        private readonly null|string $name,
    ) {}

    /**
     * @return M
     */
    public function getName(): null|string
    {
        return $this->name;
    }
}

/**
 * @template-covariant M of string|null
 *
 * @extends IntersectionOrderMember<M>
 */
final class IntersectionOrderMethod extends IntersectionOrderMember
{
}

/**
 * @param IntersectionOrderMember<string>&IntersectionOrderMethod $general_first
 * @param IntersectionOrderMethod&IntersectionOrderMember<string> $subclass_first
 */
function intersection_member_order_keeps_type_arguments(object $general_first, object $subclass_first): string
{
    return $general_first->getName() . $subclass_first->getName();
}
