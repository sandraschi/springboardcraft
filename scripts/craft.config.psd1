# craft.config.psd1 - per-repo settings for start.ps1 and scripts\release.ps1.
# Standard: mcp-central-docs\standards\rust-artcraft\CRAFT_START_AND_RELEASE.md
@{
    Name        = 'springboardcraft'
    Display     = 'SpringboardCraft'
    AppPackage  = 'springboardcraft-app'
    AppBin      = 'springboardcraft'
    AppSmoke    = @('--smoke')
    CliPackage  = 'springboardcraft-mcp'
    CliBin      = 'springboardcraft-mcp'
    CliSmoke    = @('--db', '{db}', 'demo', '--json')
    McpPackage  = 'springboardcraft-mcp'
    McpBin      = 'springboardcraft-mcp'
    McpArgs     = @('mcp')
    McpSmoke    = @('mcp')
    Installer   = $true
    Mcpb        = $true
}
