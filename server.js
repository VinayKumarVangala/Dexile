const WebSocket = require('ws');
const http = require('http');
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { exec } = require('child_process');

// Platform-specific imports
let robot, screenshot;
try {
    robot = require('robotjs');
    screenshot = require('screenshot-desktop');
} catch (error) {
    console.log('Installing required dependencies...');
    console.log('Run: npm install robotjs screenshot-desktop ws');
}

class DexileServer {
    constructor(port = 3000) {
        this.port = port;
        this.authCode = this.generateAuthCode();
        this.connectedClients = new Map();
        this.fileTransferPath = path.join(__dirname, 'transfers');
        
        // Create transfers directory
        if (!fs.existsSync(this.fileTransferPath)) {
            fs.mkdirSync(this.fileTransferPath, { recursive: true });
        }
        
        this.initializeServer();
        this.displayAuthCode();
    }

    generateAuthCode() {
        return crypto.randomBytes(4).toString('hex').toUpperCase();
    }

    displayAuthCode() {
        console.log('\n' + '='.repeat(50));
        console.log('🚀 DEXILE SERVER STARTED');
        console.log('='.repeat(50));
        console.log(`📡 Server running on port: ${this.port}`);
        console.log(`🔐 Authentication Code: ${this.authCode}`);
        console.log(`📁 File transfer directory: ${this.fileTransferPath}`);
        console.log('='.repeat(50));
        console.log('💡 Share this code with your mobile device to connect');
        console.log('⚡ Server is ready for connections...\n');
    }

    initializeServer() {
        // Create HTTP server for serving the client
        const server = http.createServer((req, res) => {
            res.writeHead(200, { 'Content-Type': 'text/html' });
            res.end(`
                <html>
                    <body style="font-family: Arial; text-align: center; padding: 50px;">
                        <h1>Dexile Server Running</h1>
                        <p>Port: ${this.port}</p>
                        <p>Auth Code: <strong>${this.authCode}</strong></p>
                        <p>Use the web client to connect remotely</p>
                    </body>
                </html>
            `);
        });

        // Create WebSocket server
        this.wss = new WebSocket.Server({ server });
        
        this.wss.on('connection', (ws, req) => {
            console.log(`📱 New connection from ${req.socket.remoteAddress}`);
            
            ws.on('message', (message) => {
                try {
                    const data = JSON.parse(message);
                    this.handleMessage(ws, data);
                } catch (error) {
                    console.error('❌ Error parsing message:', error);
                    ws.send(JSON.stringify({ type: 'error', message: 'Invalid message format' }));
                }
            });

            ws.on('close', () => {
                console.log('📱 Client disconnected');
                this.connectedClients.delete(ws);
            });

            ws.on('error', (error) => {
                console.error('❌ WebSocket error:', error);
            });
        });

        server.listen(this.port, () => {
            console.log(`Server listening on port ${this.port}`);
        });
    }

    handleMessage(ws, data) {
        switch (data.type) {
            case 'auth':
                this.handleAuthentication(ws, data);
                break;
            case 'mouse_move':
                this.handleMouseMove(data);
                break;
            case 'gesture':
                this.handleGesture(data);
                break;
            case 'keyboard':
                this.handleKeyboard(data);
                break;
            case 'file_transfer':
                this.handleFileTransfer(ws, data);
                break;
            default:
                ws.send(JSON.stringify({ type: 'error', message: 'Unknown message type' }));
        }
    }

    handleAuthentication(ws, data) {
        if (data.code === this.authCode) {
            this.connectedClients.set(ws, { authenticated: true, connectedAt: new Date() });
            ws.send(JSON.stringify({ type: 'auth_success' }));
            console.log('✅ Client authenticated successfully');
        } else {
            ws.send(JSON.stringify({ type: 'auth_failed' }));
            console.log('❌ Authentication failed');
        }
    }

    handleMouseMove(data) {
        if (!robot) {
            console.log('❌ robotjs not available');
            return;
        }

        try {
            const currentPos = robot.getMousePos();
            const newX = Math.max(0, currentPos.x + data.deltaX);
            const newY = Math.max(0, currentPos.y + data.deltaY);
            
            robot.moveMouse(newX, newY);
        } catch (error) {
            console.error('❌ Error moving mouse:', error);
        }
    }

    handleGesture(data) {
        if (!robot) {
            console.log('❌ robotjs not available');
            return;
        }

        try {
            switch (data.gesture) {
                case 'leftClick':
                    robot.mouseClick();
                    break;
                case 'rightClick':
                    robot.mouseClick('right');
                    break;
                case 'doubleClick':
                    robot.mouseClick();
                    setTimeout(() => robot.mouseClick(), 50);
                    break;
                case 'scrollUp':
                    robot.scrollMouse(1, 'up');
                    break;
                case 'scrollDown':
                    robot.scrollMouse(1, 'down');
                    break;
                case 'twoFingerSwipeLeft':
                    this.executeSwipeGesture('left');
                    break;
                case 'twoFingerSwipeRight':
                    this.executeSwipeGesture('right');
                    break;
                case 'threeFingerSwipeUp':
                    this.executeThreeFingerGesture('up');
                    break;
            }
            console.log(`🎯 Executed gesture: ${data.gesture}`);
        } catch (error) {
            console.error('❌ Error executing gesture:', error);
        }
    }

    executeSwipeGesture(direction) {
        // Simulate Alt+Tab for left/right swipe (Windows)
        if (process.platform === 'win32') {
            if (direction === 'left') {
                robot.keyTap('tab', ['alt', 'shift']);
            } else {
                robot.keyTap('tab', 'alt');
            }
        } else if (process.platform === 'darwin') {
            // macOS - simulate Command+Tab
            if (direction === 'left') {
                robot.keyTap('tab', ['cmd', 'shift']);
            } else {
                robot.keyTap('tab', 'cmd');
            }
        }
    }

    executeThreeFingerGesture(direction) {
        // Simulate Mission Control on macOS or Task View on Windows
        if (process.platform === 'win32') {
            robot.keyTap('tab', ['cmd']);
        } else if (process.platform === 'darwin') {
            robot.keyTap('f3', 'ctrl');
        }
    }

    handleKeyboard(data) {
        if (!robot) {
            console.log('❌ robotjs not available');
            return;
        }

        try {
            const modifiers = [];
            if (data.ctrlKey) modifiers.push('ctrl');
            if (data.altKey) modifiers.push('alt');
            if (data.shiftKey) modifiers.push('shift');

            // Handle special keys
            const specialKeys = {
                'Enter': 'enter',
                'Backspace': 'backspace',
                'Tab': 'tab',
                'Escape': 'escape',
                'ArrowUp': 'up',
                'ArrowDown': 'down',
                'ArrowLeft': 'left',
                'ArrowRight': 'right',
                'Delete': 'delete',
                'Home': 'home',
                'End': 'end',
                'PageUp': 'pageup',
                'PageDown': 'pagedown'
            };

            if (specialKeys[data.key]) {
                robot.keyTap(specialKeys[data.key], modifiers);
            } else if (data.key.length === 1) {
                robot.keyTap(data.key.toLowerCase(), modifiers);
            }

            console.log(`⌨️ Keyboard input: ${data.key}`);
        } catch (error) {
            console.error('❌ Error handling keyboard input:', error);
        }
    }

    handleFileTransfer(ws, data) {
        try {
            const filename = data.filename;
            const fileData = data.data;
            
            // Remove data URL prefix if present
            const base64Data = fileData.replace(/^data:.*,/, '');
            const buffer = Buffer.from(base64Data, 'base64');
            
            const filePath = path.join(this.fileTransferPath, filename);
            
            fs.writeFileSync(filePath, buffer);
            
            ws.send(JSON.stringify({
                type: 'file_received',
                filename: filename,
                path: filePath
            }));
            
            console.log(`📁 File received: ${filename} (${this.formatFileSize(buffer.length)})`);
        } catch (error) {
            console.error('❌ Error handling file transfer:', error);
            ws.send(JSON.stringify({
                type: 'error',
                message: 'File transfer failed'
            }));
        }
    }

    formatFileSize(bytes) {
        if (bytes === 0) return '0 Bytes';
        const k = 1024;
        const sizes = ['Bytes', 'KB', 'MB', 'GB'];
        const i = Math.floor(Math.log(bytes) / Math.log(k));
        return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
    }

    // Generate new auth code
    regenerateAuthCode() {
        this.authCode = this.generateAuthCode();
        console.log(`🔐 New authentication code: ${this.authCode}`);
        return this.authCode;
    }

    // Get server status
    getStatus() {
        return {
            port: this.port,
            authCode: this.authCode,
            connectedClients: this.connectedClients.size,
            fileTransferPath: this.fileTransferPath,
            uptime: process.uptime()
        };
    }

    // Shutdown server
    shutdown() {
        console.log('🛑 Shutting down Dexile server...');
        this.wss.close();
        process.exit(0);
    }
}

// Command line interface
const args = process.argv.slice(2);
const port = args[0] ? parseInt(args[0]) : 3000;

const server = new DexileServer(port);

// Handle graceful shutdown
process.on('SIGINT', () => {
    server.shutdown();
});

process.on('SIGTERM', () => {
    server.shutdown();
});

// CLI commands
process.stdin.on('data', (data) => {
    const command = data.toString().trim();
    
    switch (command) {
        case 'status':
            console.log('📊 Server Status:', server.getStatus());
            break;
        case 'newcode':
            server.regenerateAuthCode();
            break;
        case 'help':
            console.log(`
Available commands:
- status: Show server status
- newcode: Generate new authentication code
- help: Show this help message
- exit: Shutdown server
            `);
            break;
        case 'exit':
            server.shutdown();
            break;
        default:
            if (command) {
                console.log('❓ Unknown command. Type "help" for available commands.');
            }
    }
});

module.exports = DexileServer;