<?php

declare(strict_types=1);

final class PropertiesOfNode
{
    /** @var properties-of<PropertiesOfNode>|null */
    public ?array $parent = null;

    public int $id = 0;
}

final class PropertiesOfLeft
{
    /** @var properties-of<PropertiesOfRight>|null */
    public ?array $right = null;

    public int $count = 1;
}

final class PropertiesOfRight
{
    /** @var properties-of<PropertiesOfLeft>|null */
    public ?array $left = null;

    public string $name = '';
}

/**
 * @param properties-of<PropertiesOfNode> $node
 */
function properties_of_node_id(array $node): int
{
    return $node['id'];
}

/**
 * @param properties-of<PropertiesOfLeft> $left
 */
function properties_of_left_count(array $left): int
{
    return $left['count'];
}
