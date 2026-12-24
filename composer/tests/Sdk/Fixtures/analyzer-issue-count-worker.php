<?php

declare(strict_types=1);

namespace Mago\Tests\Sdk\Fixtures;

use Mago\Sdk\Analyzer\AfterAnalysisContext;
use Mago\Sdk\Analyzer\AfterAnalysisHook;
use Mago\Sdk\Analyzer\Plugin;
use Mago\Sdk\Analyzer\PluginDefinition;
use Mago\Sdk\Analyzer\PluginRegistry;
use Mago\Sdk\Extension;
use Mago\Sdk\Reporting\Issue;
use Mago\Sdk\Reporting\Level;
use Mago\Sdk\Worker;
use RuntimeException;

use function dirname;

require_once dirname(__DIR__, 4) . '/vendor/autoload.php';

/**
 * @mago-expect lint:file-name
 */
final class IssueCountPlugin implements Plugin, AfterAnalysisHook
{
    public function getDefinition(): PluginDefinition
    {
        return new PluginDefinition(
            identifier: 'issue-count-proof',
            name: 'Issue count proof',
            description: 'Reports the number of issues that the final hook received.',
        );
    }

    public function register(PluginRegistry $registry): void
    {
        $registry->registerAfterAnalysisHook($this);
    }

    public function afterAnalysis(AfterAnalysisContext $context): void
    {
        $marker = $context->codebase->getClass('Marker');
        if ($marker === null) {
            throw new RuntimeException('The final hook cannot query the marker class.');
        }

        $context->report(
            Level::Help,
            'issue-count',
            Issue::at("The final hook received {$context->analysis->issueCount} issues.", $marker->location),
        );
    }
}

(new Worker(new Extension(
    identifier: 'mago/issue-count-proof',
    name: 'Mago issue-count extension fixture',
    version: '1.0.0',
    analyzerPlugins: [new IssueCountPlugin()],
)))->run();
